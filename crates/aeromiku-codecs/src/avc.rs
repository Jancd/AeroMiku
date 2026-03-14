// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! AVC (H.264) codec support: NALU types, SPS parsing with exp-Golomb
//! decoding, DecoderConfigurationRecord, AVCC/AnnexB conversion.

use aeromiku_core::error::{ProtocolError, ProtocolResult};

// Start codes and AUD

/// 3-byte NALU start code `00 00 01`.
pub const NALU_START_CODE3: [u8; 3] = [0x00, 0x00, 0x01];

/// 4-byte NALU start code `00 00 00 01`.
pub const NALU_START_CODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Access Unit Delimiter NALU with 4-byte start code: `00 00 00 01 09 f0`.
pub const AUD_NALU: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x09, 0xf0];

// NALU type constants (H.264-AVC-ISO_IEC_14496-10, Table 7-1)

pub const NALU_TYPE_SLICE: u8 = 1;
pub const NALU_TYPE_IDR_SLICE: u8 = 5;
pub const NALU_TYPE_SEI: u8 = 6;
pub const NALU_TYPE_SPS: u8 = 7;
pub const NALU_TYPE_PPS: u8 = 8;
pub const NALU_TYPE_AUD: u8 = 9;
pub const NALU_TYPE_FD: u8 = 12; // Filler Data

// Slice types
pub const SLICE_TYPE_P: u8 = 0;
pub const SLICE_TYPE_B: u8 = 1;
pub const SLICE_TYPE_I: u8 = 2;
pub const SLICE_TYPE_SP: u8 = 3;
pub const SLICE_TYPE_SI: u8 = 4;

// NALU type helpers

/// Extract the NALU type from the first byte of an H.264 NALU (lower 5 bits).
#[inline]
pub fn parse_nalu_type(v: u8) -> u8 {
    v & 0x1f
}

/// Return a human-readable name for the given NALU first byte.
pub fn parse_nalu_type_readable(v: u8) -> &'static str {
    match parse_nalu_type(v) {
        NALU_TYPE_SLICE => "SLICE",
        NALU_TYPE_IDR_SLICE => "IDR",
        NALU_TYPE_SEI => "SEI",
        NALU_TYPE_SPS => "SPS",
        NALU_TYPE_PPS => "PPS",
        NALU_TYPE_AUD => "AUD",
        NALU_TYPE_FD => "FD",
        _ => "unknown",
    }
}

/// Check if a NALU type is a keyframe (IDR).
#[inline]
pub fn is_idr(nalu_type: u8) -> bool {
    nalu_type == NALU_TYPE_IDR_SLICE
}

/// Parse the slice type from a NALU payload (first byte = NALU header).
pub fn parse_slice_type(nalu: &[u8]) -> ProtocolResult<u8> {
    if nalu.len() < 2 {
        return Err(ProtocolError::Avc("nalu too short for slice type".into()));
    }
    let mut br = BitReader::new(&nalu[1..]);
    // skip first_mb_in_slice
    br.read_ue()?;
    let mut slice_type = br.read_ue()?;
    if slice_type > 9 {
        return Err(ProtocolError::Avc(format!(
            "invalid slice type: {}",
            slice_type
        )));
    }
    if slice_type > 4 {
        slice_type -= 5;
    }
    Ok(slice_type as u8)
}

/// Return a human-readable slice type name for the given NALU.
pub fn parse_slice_type_readable(nalu: &[u8]) -> ProtocolResult<&'static str> {
    let nalu_type = parse_nalu_type(nalu[0]);
    // These types don't carry slice data.
    match nalu_type {
        NALU_TYPE_SEI | NALU_TYPE_SPS | NALU_TYPE_PPS => return Ok(""),
        _ => {}
    }
    let t = parse_slice_type(nalu)?;
    match t {
        0 => Ok("P"),
        1 => Ok("B"),
        2 => Ok("I"),
        3 => Ok("SP"),
        4 => Ok("SI"),
        _ => Ok("unknown"),
    }
}

// Bitstream reader with exp-Golomb support

/// Bitstream reader for H.264 bitstream parsing (exp-Golomb, fixed-width fields).
pub struct BitReader<'a> {
    buf: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Read a single bit (0 or 1).
    pub fn read_bit(&mut self) -> ProtocolResult<u8> {
        self.read_bits_u8(1)
    }

    /// Read up to 8 bits into a u8.
    pub fn read_bits_u8(&mut self, num_bits: u8) -> ProtocolResult<u8> {
        debug_assert!(num_bits <= 8);
        Ok(self.read_bits_u32(num_bits)? as u8)
    }

    /// Read up to 16 bits into a u16.
    pub fn read_bits_u16(&mut self, num_bits: u8) -> ProtocolResult<u16> {
        debug_assert!(num_bits <= 16);
        Ok(self.read_bits_u32(num_bits)? as u16)
    }

    /// Read up to 32 bits into a u32.
    pub fn read_bits_u32(&mut self, mut num_bits: u8) -> ProtocolResult<u32> {
        let mut value: u32 = 0;
        while num_bits > 0 {
            if self.byte_pos >= self.buf.len() {
                return Err(ProtocolError::Avc("bit reader overrun".into()));
            }
            let space = 8 - self.bit_pos;
            if num_bits <= space {
                let shift = space - num_bits;
                value = (value << num_bits)
                    | u32::from((self.buf[self.byte_pos] >> shift) & ((1u8 << num_bits) - 1));
                self.bit_pos += num_bits;
                if self.bit_pos == 8 {
                    self.bit_pos = 0;
                    self.byte_pos += 1;
                }
                return Ok(value);
            }
            let bits_to_read = space;
            value = (value << bits_to_read)
                | u32::from(self.buf[self.byte_pos] & ((1u8 << bits_to_read) - 1));
            num_bits -= bits_to_read;
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(value)
    }

    /// Read up to 64 bits into a u64.
    pub fn read_bits_u64(&mut self, mut num_bits: u8) -> ProtocolResult<u64> {
        let mut value: u64 = 0;
        while num_bits > 0 {
            if self.byte_pos >= self.buf.len() {
                return Err(ProtocolError::Avc("bit reader overrun (u64)".into()));
            }
            let space = 8 - self.bit_pos;
            if num_bits <= space {
                let shift = space - num_bits;
                value = (value << num_bits)
                    | u64::from((self.buf[self.byte_pos] >> shift) & ((1u8 << num_bits) - 1));
                self.bit_pos += num_bits;
                if self.bit_pos == 8 {
                    self.bit_pos = 0;
                    self.byte_pos += 1;
                }
                return Ok(value);
            }
            let bits_to_read = space;
            value = (value << bits_to_read)
                | u64::from(self.buf[self.byte_pos] & ((1u8 << bits_to_read) - 1));
            num_bits -= bits_to_read;
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(value)
    }

    /// Skip `n` bits.
    pub fn skip_bits(&mut self, mut n: u32) -> ProtocolResult<()> {
        while n > 0 {
            if self.byte_pos >= self.buf.len() {
                return Err(ProtocolError::Avc("bit reader overrun during skip".into()));
            }
            let space = (8 - self.bit_pos) as u32;
            if n <= space {
                self.bit_pos += n as u8;
                if self.bit_pos == 8 {
                    self.bit_pos = 0;
                    self.byte_pos += 1;
                }
                return Ok(());
            }
            n -= space;
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(())
    }

    /// Read an unsigned exp-Golomb coded value (ue(v)).
    pub fn read_ue(&mut self) -> ProtocolResult<u32> {
        let mut leading_zeros: u32 = 0;
        loop {
            let bit = self.read_bit()?;
            if bit != 0 {
                break;
            }
            leading_zeros += 1;
            if leading_zeros > 31 {
                return Err(ProtocolError::Avc(
                    "exp-golomb: too many leading zeros".into(),
                ));
            }
        }
        if leading_zeros == 0 {
            return Ok(0);
        }
        let suffix = self.read_bits_u32(leading_zeros as u8)?;
        Ok((1u32 << leading_zeros) - 1 + suffix)
    }

    /// Read a signed exp-Golomb coded value (se(v)).
    pub fn read_se(&mut self) -> ProtocolResult<i32> {
        let code = self.read_ue()?;
        let value = ((code + 1) / 2) as i32;
        if code & 1 == 0 {
            Ok(-value)
        } else {
            Ok(value)
        }
    }
}

// SPS

/// Sequence Parameter Set (ISO-14496-10, 7.3.2.1).
#[derive(Debug, Clone, Default)]
pub struct Sps {
    pub profile_idc: u8,
    pub constraint_set0_flag: u8,
    pub constraint_set1_flag: u8,
    pub constraint_set2_flag: u8,
    pub level_idc: u8,
    pub sps_id: u32,

    pub chroma_format_idc: u32,
    pub residual_color_transform_flag: u8,
    pub bit_depth_luma: u32,
    pub bit_depth_chroma: u32,
    pub transform_bypass: u8,

    pub log2_max_frame_num_minus4: u32,
    pub pic_order_cnt_type: u32,
    pub log2_max_pic_order_cnt_lsb: u32,

    pub num_ref_frames: u32,
    pub gaps_in_frame_num_value_allowed_flag: u8,
    pub pic_width_in_mbs_minus_one: u32,
    pub pic_height_in_map_units_minus_one: u32,

    pub frame_mbs_only_flag: u8,
    pub mb_adaptive_frame_field_flag: u8,

    pub direct_8x8_inference_flag: u8,

    pub frame_cropping_flag: u8,
    pub frame_crop_left_offset: u32,
    pub frame_crop_right_offset: u32,
    pub frame_crop_top_offset: u32,
    pub frame_crop_bottom_offset: u32,

    pub sar_num: u32,
    pub sar_den: u32,
}

/// AVC context extracted from SPS.
#[derive(Debug, Clone, Default)]
pub struct AvcContext {
    pub profile: u8,
    pub level: u8,
    pub width: u32,
    pub height: u32,
    pub sps: Sps,
}

/// Decoder Configuration Record (H.264-AVC-ISO_IEC_14496-15, 5.2.4).
#[derive(Debug, Clone, Default)]
pub struct DecoderConfigurationRecord {
    pub configuration_version: u8,
    pub avc_profile_indication: u8,
    pub profile_compatibility: u8,
    pub avc_level_indication: u8,
    pub length_size_minus_one: u8,
    pub num_of_sps: u8,
    pub sps_length: u16,
    pub num_of_pps: u8,
    pub pps_length: u16,
}

// SPS parsing

/// Parse an SPS NALU (including the 1-byte NALU header) into an [`AvcContext`].
pub fn parse_sps(payload: &[u8], ctx: &mut AvcContext) -> ProtocolResult<()> {
    let mut br = BitReader::new(payload);
    let mut sps = Sps::default();

    parse_sps_basic(&mut br, &mut sps)?;
    ctx.profile = sps.profile_idc;
    ctx.level = sps.level_idc;

    // Parse extended fields; if this fails we still use the basic fields.
    let _ = parse_sps_extended(&mut br, &mut sps);

    ctx.width = (sps.pic_width_in_mbs_minus_one + 1) * 16
        - (sps.frame_crop_left_offset + sps.frame_crop_right_offset) * 2;
    ctx.height = (2 - sps.frame_mbs_only_flag as u32)
        * (sps.pic_height_in_map_units_minus_one + 1)
        * 16
        - (sps.frame_crop_top_offset + sps.frame_crop_bottom_offset) * 2;

    ctx.sps = sps;
    Ok(())
}

/// Convenience wrapper: parse an SPS and return only width/height/profile/level.
pub fn parse_sps_info(sps: &[u8]) -> ProtocolResult<AvcContext> {
    let mut ctx = AvcContext::default();
    parse_sps(sps, &mut ctx)?;
    Ok(ctx)
}

fn parse_sps_basic(br: &mut BitReader<'_>, sps: &mut Sps) -> ProtocolResult<()> {
    // NALU header byte (should be 0x67 for SPS)
    let _nalu_header = br.read_bits_u8(8)?;

    sps.profile_idc = br.read_bits_u8(8)?;
    sps.constraint_set0_flag = br.read_bits_u8(1)?;
    sps.constraint_set1_flag = br.read_bits_u8(1)?;
    sps.constraint_set2_flag = br.read_bits_u8(1)?;
    // reserved 5 bits
    br.skip_bits(5)?;
    sps.level_idc = br.read_bits_u8(8)?;
    sps.sps_id = br.read_ue()?;
    if sps.sps_id >= 32 {
        return Err(ProtocolError::Avc(format!(
            "invalid sps_id: {}",
            sps.sps_id
        )));
    }
    Ok(())
}

fn parse_sps_extended(br: &mut BitReader<'_>, sps: &mut Sps) -> ProtocolResult<()> {
    match sps.profile_idc {
        100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 => {
            sps.chroma_format_idc = br.read_ue()?;
            if sps.chroma_format_idc == 3 {
                sps.residual_color_transform_flag = br.read_bits_u8(1)?;
            }
            sps.bit_depth_luma = br.read_ue()? + 8;
            sps.bit_depth_chroma = br.read_ue()? + 8;
            sps.transform_bypass = br.read_bits_u8(1)?;

            let seq_scaling_matrix_present = br.read_bits_u8(1)?;
            if seq_scaling_matrix_present == 1 {
                let loop_count = if sps.chroma_format_idc == 3 { 12 } else { 8 };
                for i in 0..loop_count {
                    let present = br.read_bits_u8(1)?;
                    if present == 0 {
                        continue;
                    }
                    let mut last_scale: i32 = 8;
                    let mut next_scale: i32 = 8;
                    let size = if i >= 6 { 64 } else { 16 };
                    for _j in 0..size {
                        if next_scale != 0 {
                            let delta_scale = br.read_se()?;
                            next_scale = (last_scale + delta_scale) & 0xff;
                        }
                        if next_scale != 0 {
                            last_scale = next_scale;
                        }
                    }
                }
            }
        }
        _ => {
            sps.chroma_format_idc = 1;
            sps.bit_depth_luma = 8;
            sps.bit_depth_chroma = 8;
        }
    }

    sps.log2_max_frame_num_minus4 = br.read_ue()?;
    sps.pic_order_cnt_type = br.read_ue()?;

    if sps.pic_order_cnt_type == 0 {
        sps.log2_max_pic_order_cnt_lsb = br.read_ue()? + 4;
    } else if sps.pic_order_cnt_type == 1 {
        // delta_pic_order_always_zero_flag
        br.skip_bits(1)?;
        // offset_for_non_ref_pic
        br.read_se()?;
        // offset_for_top_to_bottom_field
        br.read_se()?;
        let num_ref_frames_in_poc_cycle = br.read_ue()?;
        for _ in 0..num_ref_frames_in_poc_cycle {
            br.read_se()?;
        }
    }

    sps.num_ref_frames = br.read_ue()?;
    sps.gaps_in_frame_num_value_allowed_flag = br.read_bits_u8(1)?;
    sps.pic_width_in_mbs_minus_one = br.read_ue()?;
    sps.pic_height_in_map_units_minus_one = br.read_ue()?;

    sps.frame_mbs_only_flag = br.read_bits_u8(1)?;
    if sps.frame_mbs_only_flag == 0 {
        sps.mb_adaptive_frame_field_flag = br.read_bits_u8(1)?;
    }

    sps.direct_8x8_inference_flag = br.read_bits_u8(1)?;

    sps.frame_cropping_flag = br.read_bits_u8(1)?;
    if sps.frame_cropping_flag == 1 {
        sps.frame_crop_left_offset = br.read_ue()?;
        sps.frame_crop_right_offset = br.read_ue()?;
        sps.frame_crop_top_offset = br.read_ue()?;
        sps.frame_crop_bottom_offset = br.read_ue()?;
    }

    // VUI parameters
    let vui_present = br.read_bits_u8(1)?;
    if vui_present == 1 {
        let aspect_ratio_info_present = br.read_bits_u8(1)?;
        if aspect_ratio_info_present == 1 {
            let ari = br.read_bits_u8(8)?;
            if ari == 0xff {
                // Extended SAR
                sps.sar_num = br.read_bits_u16(16)? as u32;
                sps.sar_den = br.read_bits_u16(16)? as u32;
            } else if (ari as usize) < SAR_MAPPING.len() {
                sps.sar_num = SAR_MAPPING[ari as usize].0;
                sps.sar_den = SAR_MAPPING[ari as usize].1;
            }
        }
    }

    if sps.sar_den == 0 {
        sps.sar_num = 1;
        sps.sar_den = 1;
    }

    Ok(())
}

/// SAR (Sample Aspect Ratio) mapping table indexed by aspect_ratio_idc.
const SAR_MAPPING: [(u32, u32); 17] = [
    (0, 1),
    (1, 1),
    (12, 11),
    (10, 11),
    (16, 11),
    (40, 33),
    (24, 11),
    (20, 11),
    (32, 11),
    (80, 33),
    (18, 11),
    (15, 11),
    (64, 33),
    (160, 99),
    (4, 3),
    (3, 2),
    (2, 1),
];

// NALU start code iteration (AnnexB)

/// Find the first NALU start code starting from position `start`.
///
/// Returns `Some((pos, length))` where `pos` is the start code position
/// (inclusive) and `length` is 3 or 4. Returns `None` if no start code found.
pub fn find_nalu_start_code(nalu: &[u8], start: usize) -> Option<(usize, usize)> {
    if start >= nalu.len() {
        return None;
    }
    let mut count: usize = 0;
    for i in start..nalu.len() {
        match nalu[i] {
            0 => count += 1,
            1 if count >= 2 => {
                return Some((i - count, count + 1));
            }
            _ => count = 0,
        }
    }
    None
}

/// Iterate over AnnexB NALUs, calling `handler` for each one (without start codes).
pub fn iterate_nalu_annexb<F>(nals: &[u8], mut handler: F) -> ProtocolResult<()>
where
    F: FnMut(&[u8]),
{
    if nals.is_empty() {
        return Err(ProtocolError::Avc("empty annexb buffer".into()));
    }
    let (pre_pos, pre_length) = match find_nalu_start_code(nals, 0) {
        Some(v) => v,
        None => {
            handler(nals);
            return Err(ProtocolError::Avc(
                "no start code found in annexb data".into(),
            ));
        }
    };

    let mut pre_pos = pre_pos;
    let mut pre_length = pre_length;

    loop {
        let start = pre_pos + pre_length;
        match find_nalu_start_code(nals, start) {
            Some((pos, length)) => {
                if start < pos {
                    handler(&nals[start..pos]);
                } else {
                    return Err(ProtocolError::Avc("invalid annexb nalu boundary".into()));
                }
                pre_pos = pos;
                pre_length = length;
            }
            None => {
                if start < nals.len() {
                    handler(&nals[start..]);
                    return Ok(());
                } else {
                    return Err(ProtocolError::Avc(
                        "annexb: trailing start code with no data".into(),
                    ));
                }
            }
        }
    }
}

/// Split an AnnexB byte stream into individual NALUs (without start codes).
pub fn split_nalu_annexb(nals: &[u8]) -> ProtocolResult<Vec<Vec<u8>>> {
    let mut list = Vec::new();
    iterate_nalu_annexb(nals, |nal| {
        list.push(nal.to_vec());
    })?;
    Ok(list)
}

// NALU AVCC iteration

/// Iterate over AVCC-formatted NALUs (4-byte big-endian length prefix).
pub fn iterate_nalu_avcc<F>(nals: &[u8], mut handler: F) -> ProtocolResult<()>
where
    F: FnMut(&[u8]),
{
    if nals.is_empty() {
        return Err(ProtocolError::Avc("empty avcc buffer".into()));
    }
    let mut pos = 0;
    loop {
        if nals.len() - pos < 4 {
            return Err(ProtocolError::Avc("avcc: incomplete length prefix".into()));
        }
        let length = u32::from_be_bytes([
            nals[pos],
            nals[pos + 1],
            nals[pos + 2],
            nals[pos + 3],
        ]) as usize;
        pos += 4;

        if pos > nals.len() {
            return Err(ProtocolError::Avc("avcc: buffer overrun".into()));
        }

        let epos = pos + length;
        if epos < nals.len() {
            // Not the last NALU.
            if length == 0 {
                tracing::warn!("avcc nalu length equal 0, skipping");
                continue;
            }
            handler(&nals[pos..epos]);
            pos = epos;
        } else if epos == nals.len() {
            // Last NALU.
            if length == 0 {
                tracing::warn!("avcc nalu length equal 0, skipping");
                continue;
            }
            handler(&nals[pos..epos]);
            return Ok(());
        } else {
            // Length exceeds remaining data.
            handler(&nals[pos..]);
            return Err(ProtocolError::Avc("avcc: nalu length exceeds buffer".into()));
        }
    }
}

/// Split an AVCC byte stream into individual NALUs (without length prefixes).
pub fn split_nalu_avcc(nals: &[u8]) -> ProtocolResult<Vec<Vec<u8>>> {
    let mut list = Vec::new();
    iterate_nalu_avcc(nals, |nal| {
        list.push(nal.to_vec());
    })?;
    Ok(list)
}

// AVCC <-> AnnexB conversion

/// Convert AVCC-formatted NALUs to AnnexB format.
pub fn avcc_to_annexb(nals: &[u8]) -> ProtocolResult<Vec<u8>> {
    let mut ret = Vec::with_capacity(nals.len());
    iterate_nalu_avcc(nals, |nal| {
        ret.extend_from_slice(&NALU_START_CODE4);
        ret.extend_from_slice(nal);
    })?;
    Ok(ret)
}

/// Convert AnnexB-formatted NALUs to AVCC format.
pub fn annexb_to_avcc(nals: &[u8]) -> ProtocolResult<Vec<u8>> {
    let mut ret = Vec::with_capacity(nals.len() + 16);
    iterate_nalu_annexb(nals, |nal| {
        let len_bytes = (nal.len() as u32).to_be_bytes();
        ret.extend_from_slice(&len_bytes);
        ret.extend_from_slice(nal);
    })?;
    Ok(ret)
}

// Seq Header (AVCC DecoderConfigurationRecord) parsing

/// Parse SPS and PPS from an AVCC Seq Header payload.
///
/// The `payload` is the rtmp message payload (or flv tag payload),
/// including the 2-byte type header and 3-byte CTS prefix (5 bytes total).
///
/// Returns `(sps, pps)` as owned byte vectors.
pub fn parse_sps_pps_from_seq_header(payload: &[u8]) -> ProtocolResult<(Vec<u8>, Vec<u8>)> {
    if payload.len() < 13 {
        return Err(ProtocolError::Avc("seq header too short".into()));
    }
    if payload[0] != 0x17
        || payload[1] != 0x00
        || payload[2] != 0
        || payload[3] != 0
        || payload[4] != 0
    {
        return Err(ProtocolError::Avc("invalid avc seq header prefix".into()));
    }

    let mut index = 10;
    let num_of_sps = (payload[index] & 0x1F) as usize;
    index += 1;
    if num_of_sps != 1 {
        return Err(ProtocolError::Avc(format!(
            "expected 1 SPS, got {}",
            num_of_sps
        )));
    }

    let sps_length =
        u16::from_be_bytes([payload[index], payload[index + 1]]) as usize;
    index += 2;

    if payload.len() < 13 + sps_length {
        return Err(ProtocolError::Avc("seq header sps truncated".into()));
    }

    let sps = payload[index..index + sps_length].to_vec();
    index += sps_length;

    if payload.len() < 16 + sps_length {
        return Err(ProtocolError::Avc(
            "seq header too short for pps count".into(),
        ));
    }

    let num_of_pps = (payload[index] & 0x1F) as usize;
    index += 1;
    if num_of_pps != 1 {
        return Err(ProtocolError::Avc(format!(
            "expected 1 PPS, got {}",
            num_of_pps
        )));
    }
    let pps_length =
        u16::from_be_bytes([payload[index], payload[index + 1]]) as usize;
    index += 2;

    if payload.len() < 16 + sps_length + pps_length {
        return Err(ProtocolError::Avc("seq header pps truncated".into()));
    }

    let pps = payload[index..index + pps_length].to_vec();
    Ok((sps, pps))
}

/// Parse SPS and PPS lists from an AVCC Seq Header, allowing multiple SPS/PPS.
///
/// Returns `(sps_list, pps_list)`.
fn parse_sps_pps_list_from_seq_header(
    payload: &[u8],
) -> ProtocolResult<(Vec<Vec<u8>>, Vec<Vec<u8>>)> {
    if payload.len() < 5 {
        return Err(ProtocolError::Avc("seq header too short".into()));
    }
    if payload[..5] != [0x17, 0x00, 0x00, 0x00, 0x00] {
        return Err(ProtocolError::Avc("invalid avc seq header prefix".into()));
    }

    let mut index = 10;
    if index >= payload.len() {
        return Err(ProtocolError::Avc("seq header too short at sps count".into()));
    }

    let num_of_sps = (payload[index] & 0x1F) as usize;
    index += 1;
    let mut sps_list = Vec::with_capacity(num_of_sps);

    for _ in 0..num_of_sps {
        if index + 2 > payload.len() {
            return Err(ProtocolError::Avc("seq header truncated at sps length".into()));
        }
        let sps_len = u16::from_be_bytes([payload[index], payload[index + 1]]) as usize;
        index += 2;
        if index + sps_len > payload.len() {
            return Err(ProtocolError::Avc("seq header truncated at sps data".into()));
        }
        sps_list.push(payload[index..index + sps_len].to_vec());
        index += sps_len;
    }

    if index >= payload.len() {
        return Err(ProtocolError::Avc("seq header too short at pps count".into()));
    }

    let num_of_pps = (payload[index] & 0x1F) as usize;
    index += 1;
    let mut pps_list = Vec::with_capacity(num_of_pps);

    for _ in 0..num_of_pps {
        if index + 2 > payload.len() {
            return Err(ProtocolError::Avc("seq header truncated at pps length".into()));
        }
        let pps_len = u16::from_be_bytes([payload[index], payload[index + 1]]) as usize;
        index += 2;
        if index + pps_len > payload.len() {
            return Err(ProtocolError::Avc("seq header truncated at pps data".into()));
        }
        pps_list.push(payload[index..index + pps_len].to_vec());
        index += pps_len;
    }

    Ok((sps_list, pps_list))
}

/// Convert an AVCC Seq Header to AnnexB format (with 4-byte start codes).
///
/// Supports multiple SPS/PPS entries.
pub fn sps_pps_seq_header_to_annexb(payload: &[u8]) -> ProtocolResult<Vec<u8>> {
    let (sps_list, pps_list) = parse_sps_pps_list_from_seq_header(payload)?;
    let mut ret = Vec::with_capacity(payload.len());
    for sps in &sps_list {
        ret.extend_from_slice(&NALU_START_CODE4);
        ret.extend_from_slice(sps);
    }
    for pps in &pps_list {
        ret.extend_from_slice(&NALU_START_CODE4);
        ret.extend_from_slice(pps);
    }
    Ok(ret)
}

/// Build AnnexB from raw SPS and PPS NALUs (each prefixed with 4-byte start code).
pub fn build_sps_pps_to_annexb(sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut ret = Vec::with_capacity(4 + sps.len() + 4 + pps.len());
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(sps);
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(pps);
    ret
}

/// Build an AVCC Seq Header from raw SPS and PPS NALUs.
pub fn build_seq_header_from_sps_pps(sps: &[u8], pps: &[u8]) -> ProtocolResult<Vec<u8>> {
    let mut ctx = AvcContext::default();
    parse_sps(sps, &mut ctx)?;

    let mut sh = vec![0u8; 16 + sps.len() + pps.len()];
    sh[0] = 0x17;
    sh[1] = 0x00;
    sh[2] = 0x00;
    sh[3] = 0x00;
    sh[4] = 0x00;

    // H.264-AVC-ISO_IEC_14496-15, 5.2.4
    sh[5] = 0x01; // configurationVersion
    sh[6] = ctx.profile; // AVCProfileIndication
    sh[7] = 0x00; // profile_compatibility
    sh[8] = ctx.level; // AVCLevelIndication
    sh[9] = 0xFF; // lengthSizeMinusOne = 3 (4 bytes), with reserved bits

    sh[10] = 0xE1; // numOfSequenceParameterSets = 1, with reserved bits

    sh[11] = ((sps.len() >> 8) & 0xFF) as u8;
    sh[12] = (sps.len() & 0xFF) as u8;

    let mut i = 13;
    sh[i..i + sps.len()].copy_from_slice(sps);
    i += sps.len();

    sh[i] = 0x01; // numOfPictureParameterSets = 1
    i += 1;

    sh[i] = ((pps.len() >> 8) & 0xFF) as u8;
    sh[i + 1] = (pps.len() & 0xFF) as u8;
    i += 2;

    sh[i..i + pps.len()].copy_from_slice(pps);

    Ok(sh)
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_nalu_type() {
        assert_eq!(parse_nalu_type(0x67), NALU_TYPE_SPS);
        assert_eq!(parse_nalu_type(0x68), NALU_TYPE_PPS);
        assert_eq!(parse_nalu_type(0x65), NALU_TYPE_IDR_SLICE);
        assert_eq!(parse_nalu_type(0x41), NALU_TYPE_SLICE);
        assert_eq!(parse_nalu_type(0x06), NALU_TYPE_SEI);
        assert_eq!(parse_nalu_type(0x09), NALU_TYPE_AUD);
    }

    #[test]
    fn test_nalu_type_readable() {
        assert_eq!(parse_nalu_type_readable(0x67), "SPS");
        assert_eq!(parse_nalu_type_readable(0x68), "PPS");
        assert_eq!(parse_nalu_type_readable(0x65), "IDR");
        assert_eq!(parse_nalu_type_readable(0xFF), "unknown");
    }

    #[test]
    fn test_is_idr() {
        assert!(is_idr(NALU_TYPE_IDR_SLICE));
        assert!(!is_idr(NALU_TYPE_SLICE));
    }

    #[test]
    fn test_find_nalu_start_code() {
        let data = [0x00, 0x00, 0x00, 0x01, 0x67, 0x00, 0x00, 0x01, 0x68];
        let (pos, len) = find_nalu_start_code(&data, 0).unwrap();
        assert_eq!(pos, 0);
        assert_eq!(len, 4);

        let (pos2, len2) = find_nalu_start_code(&data, 4).unwrap();
        assert_eq!(pos2, 5);
        assert_eq!(len2, 3);
    }

    #[test]
    fn test_find_no_start_code() {
        let data = [0x67, 0x42, 0x00, 0x1e];
        assert!(find_nalu_start_code(&data, 0).is_none());
    }

    #[test]
    fn test_iterate_nalu_annexb() {
        let mut data = Vec::new();
        data.extend_from_slice(&NALU_START_CODE4);
        data.extend_from_slice(&[0x67, 0x42, 0x00, 0x1e]);
        data.extend_from_slice(&NALU_START_CODE4);
        data.extend_from_slice(&[0x68, 0xce, 0x38, 0x80]);

        let nalus = split_nalu_annexb(&data).unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], &[0x67, 0x42, 0x00, 0x1e]);
        assert_eq!(nalus[1], &[0x68, 0xce, 0x38, 0x80]);
    }

    #[test]
    fn test_iterate_nalu_avcc() {
        let nalu1 = [0x67, 0x42, 0x00, 0x1e];
        let nalu2 = [0x68, 0xce, 0x38, 0x80];
        let mut data = Vec::new();
        data.extend_from_slice(&(nalu1.len() as u32).to_be_bytes());
        data.extend_from_slice(&nalu1);
        data.extend_from_slice(&(nalu2.len() as u32).to_be_bytes());
        data.extend_from_slice(&nalu2);

        let nalus = split_nalu_avcc(&data).unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], &nalu1[..]);
        assert_eq!(nalus[1], &nalu2[..]);
    }

    #[test]
    fn test_avcc_annexb_roundtrip() {
        let nalu1 = [0x67, 0x42, 0x00, 0x1e];
        let nalu2 = [0x68, 0xce, 0x38, 0x80];

        let mut avcc = Vec::new();
        avcc.extend_from_slice(&(nalu1.len() as u32).to_be_bytes());
        avcc.extend_from_slice(&nalu1);
        avcc.extend_from_slice(&(nalu2.len() as u32).to_be_bytes());
        avcc.extend_from_slice(&nalu2);

        let annexb = avcc_to_annexb(&avcc).unwrap();
        let avcc2 = annexb_to_avcc(&annexb).unwrap();

        let nalus = split_nalu_avcc(&avcc2).unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], &nalu1[..]);
        assert_eq!(nalus[1], &nalu2[..]);
    }

    #[test]
    fn test_exp_golomb() {
        // ue(0) = 1        (1 bit)
        // ue(1) = 010      (3 bits)
        // ue(2) = 011      (3 bits)
        // ue(3) = 00100    (5 bits)
        // Total: 1 010 011 00100 ... = 1010_0110_0100_0000 = 0xA640
        let data = [0xA6, 0x40];
        let mut br = BitReader::new(&data);
        assert_eq!(br.read_ue().unwrap(), 0);
        assert_eq!(br.read_ue().unwrap(), 1);
        assert_eq!(br.read_ue().unwrap(), 2);
        assert_eq!(br.read_ue().unwrap(), 3);
    }

    #[test]
    fn test_signed_exp_golomb() {
        // se mapping: code_num -> value
        // 0 -> 0, 1 -> 1, 2 -> -1, 3 -> 2, 4 -> -2
        // ue(0)=1, ue(1)=010, ue(2)=011, ue(3)=00100, ue(4)=00101
        // Bits: 1 010 011 00100 00101 = 17 bits -> 3 bytes padded
        //   bit0..6:  1 010 011               = byte0 bits 0-6
        //   bit7..11: 00100                    = byte0 bit7 + byte1 bits 0-3
        //   bit12..16: 00101                   = byte1 bits 4-7 + byte2 bit0
        // byte0: 10100110 = 0xA6
        // byte1: 01000010 = 0x42
        // byte2: 10000000 = 0x80
        let data = [0xA6, 0x42, 0x80];
        let mut br = BitReader::new(&data);
        assert_eq!(br.read_se().unwrap(), 0);
        assert_eq!(br.read_se().unwrap(), 1);
        assert_eq!(br.read_se().unwrap(), -1);
        assert_eq!(br.read_se().unwrap(), 2);
        assert_eq!(br.read_se().unwrap(), -2);
    }

    #[test]
    fn test_build_sps_pps_to_annexb() {
        let sps = [0x67, 0x42, 0x00, 0x1e];
        let pps = [0x68, 0xce];
        let annexb = build_sps_pps_to_annexb(&sps, &pps);
        assert_eq!(
            annexb,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e, 0x00, 0x00, 0x00, 0x01, 0x68,
                0xce
            ]
        );
    }
}
