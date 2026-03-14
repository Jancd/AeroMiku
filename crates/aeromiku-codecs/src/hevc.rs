// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! HEVC (H.265) codec support: NALU types, VPS/SPS parsing,
//! DecoderConfigurationRecord, AVCC/AnnexB conversion.

use aeromiku_core::error::{ProtocolError, ProtocolResult};

use crate::avc::BitReader;

// Start codes and AUD

/// 4-byte NALU start code `00 00 00 01`.
pub const NALU_START_CODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// HEVC Access Unit Delimiter NALU with 4-byte start code: `00 00 00 01 46 01 10`.
pub const AUD_NALU: [u8; 7] = [0x00, 0x00, 0x00, 0x01, 0x46, 0x01, 0x10];

// NALU type constants (ISO_IEC_23008-2, Table 7-1)

pub const NALU_TYPE_SLICE_TRAIL_N: u8 = 0;
pub const NALU_TYPE_SLICE_TRAIL_R: u8 = 1;
pub const NALU_TYPE_SLICE_TSA_N: u8 = 2;
pub const NALU_TYPE_SLICE_TSA_R: u8 = 3;
pub const NALU_TYPE_SLICE_STSA_N: u8 = 4;
pub const NALU_TYPE_SLICE_STSA_R: u8 = 5;
pub const NALU_TYPE_SLICE_RADL_N: u8 = 6;
pub const NALU_TYPE_SLICE_RADL_R: u8 = 7;
pub const NALU_TYPE_SLICE_RASL_N: u8 = 8;
pub const NALU_TYPE_SLICE_RASL_R: u8 = 9;

pub const NALU_TYPE_SLICE_BLA_W_LP: u8 = 16;
pub const NALU_TYPE_SLICE_BLA_W_RADL: u8 = 17;
pub const NALU_TYPE_SLICE_BLA_N_LP: u8 = 18;
pub const NALU_TYPE_SLICE_IDR: u8 = 19;
pub const NALU_TYPE_SLICE_IDR_N_LP: u8 = 20;
pub const NALU_TYPE_SLICE_CRA_NUT: u8 = 21;
pub const NALU_TYPE_SLICE_RSV_IRAP_VCL22: u8 = 22;
pub const NALU_TYPE_SLICE_RSV_IRAP_VCL23: u8 = 23;

pub const NALU_TYPE_VPS: u8 = 32;
pub const NALU_TYPE_SPS: u8 = 33;
pub const NALU_TYPE_PPS: u8 = 34;
pub const NALU_TYPE_AUD: u8 = 35;
pub const NALU_TYPE_SEI: u8 = 39;
pub const NALU_TYPE_SEI_SUFFIX: u8 = 40;

// NALU type helpers

/// Extract the NALU type from the first byte of an HEVC NALU.
///
/// HEVC NAL Unit Header (2 bytes):
/// ```text
/// +---------------+---------------+
/// |F| Type(6)  | LayerId(6)| TID |
/// +---------------+---------------+
/// ```
/// Type is bits [1..6] of the first byte: `(v & 0x7E) >> 1`
#[inline]
pub fn parse_nalu_type(v: u8) -> u8 {
    (v & 0x7E) >> 1
}

/// Return a human-readable name for the given HEVC NALU first byte.
pub fn parse_nalu_type_readable(v: u8) -> &'static str {
    match parse_nalu_type(v) {
        NALU_TYPE_SLICE_TRAIL_N => "TrailN",
        NALU_TYPE_SLICE_TRAIL_R => "TrailR",
        NALU_TYPE_SLICE_TSA_N => "TsaN",
        NALU_TYPE_SLICE_TSA_R => "TsaR",
        NALU_TYPE_SLICE_STSA_N => "StsaN",
        NALU_TYPE_SLICE_STSA_R => "StsaR",
        NALU_TYPE_SLICE_RADL_N => "RadlN",
        NALU_TYPE_SLICE_RADL_R => "RadlR",
        NALU_TYPE_SLICE_RASL_N => "RaslN",
        NALU_TYPE_SLICE_RASL_R => "RaslR",
        NALU_TYPE_SLICE_BLA_W_LP => "BlaWlp",
        NALU_TYPE_SLICE_BLA_W_RADL => "BlaWradl",
        NALU_TYPE_SLICE_BLA_N_LP => "BlaNlp",
        NALU_TYPE_SLICE_IDR => "IDR",
        NALU_TYPE_SLICE_IDR_N_LP => "IDRNLP",
        NALU_TYPE_SLICE_CRA_NUT => "CRANUT",
        NALU_TYPE_SLICE_RSV_IRAP_VCL22 => "IrapVcl22",
        NALU_TYPE_SLICE_RSV_IRAP_VCL23 => "IrapVcl23",
        NALU_TYPE_VPS => "VPS",
        NALU_TYPE_SPS => "SPS",
        NALU_TYPE_PPS => "PPS",
        NALU_TYPE_AUD => "AUD",
        NALU_TYPE_SEI => "SEI",
        NALU_TYPE_SEI_SUFFIX => "SEISuffix",
        _ => "unknown",
    }
}

/// Returns true if this is an IRAP (Intra Random Access Point) NALU type.
///
/// IRAP types: BLA, IDR, CRA (types 16..=23).
#[inline]
pub fn is_irap_nalu(typ: u8) -> bool {
    typ >= NALU_TYPE_SLICE_BLA_W_LP && typ <= NALU_TYPE_SLICE_RSV_IRAP_VCL23
}

// HEVC Context

/// HEVC context holding parsed VPS/SPS fields and HVCC parameters.
#[derive(Debug, Clone)]
pub struct HevcContext {
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,

    pub configuration_version: u8,

    pub general_profile_space: u8,
    pub general_tier_flag: u8,
    pub general_profile_idc: u8,
    pub general_profile_compatibility_flags: u32,
    pub general_constraint_indicator_flags: u64,
    pub general_level_idc: u8,

    pub length_size_minus_one: u8,

    pub num_temporal_layers: u8,
    pub temporal_id_nested: u8,

    pub chroma_format: u8,
    pub bit_depth_luma_minus8: u8,
    pub bit_depth_chroma_minus8: u8,
}

impl Default for HevcContext {
    fn default() -> Self {
        Self::new()
    }
}

impl HevcContext {
    /// Create a new context with default values matching the Go `newContext()`.
    pub fn new() -> Self {
        Self {
            pic_width_in_luma_samples: 0,
            pic_height_in_luma_samples: 0,
            configuration_version: 1,
            general_profile_space: 0,
            general_tier_flag: 0,
            general_profile_idc: 0,
            general_profile_compatibility_flags: 0xFFFFFFFF,
            general_constraint_indicator_flags: 0xFFFFFFFFFFFF,
            general_level_idc: 0,
            length_size_minus_one: 3, // 4 bytes
            num_temporal_layers: 0,
            temporal_id_nested: 0,
            chroma_format: 0,
            bit_depth_luma_minus8: 0,
            bit_depth_chroma_minus8: 0,
        }
    }
}

// NAL to RBSP conversion

/// Remove emulation prevention bytes (0x00 0x00 0x03 -> 0x00 0x00).
fn nal_to_rbsp(nal: &[u8]) -> Vec<u8> {
    let mut rbsp = Vec::with_capacity(nal.len());
    let mut i = 0;
    while i < nal.len() {
        if i + 2 < nal.len() && nal[i] == 0x00 && nal[i + 1] == 0x00 && nal[i + 2] == 0x03 {
            rbsp.push(0x00);
            rbsp.push(0x00);
            i += 3; // skip the 0x03
        } else {
            rbsp.push(nal[i]);
            i += 1;
        }
    }
    rbsp
}

// VPS parsing

/// Parse a VPS NALU (including the 2-byte NALU header) into an [`HevcContext`].
pub fn parse_vps(vps: &[u8], ctx: &mut HevcContext) -> ProtocolResult<()> {
    if vps.len() < 2 {
        return Err(ProtocolError::Hevc("VPS too short".into()));
    }

    let rbsp = nal_to_rbsp(&vps[2..]);
    let mut br = BitReader::new(&rbsp);

    // vps_video_parameter_set_id u(4)
    // vps_reserved_three_2bits   u(2)
    // vps_max_layers_minus1      u(6)
    br.skip_bits(12)?;

    // vps_max_sub_layers_minus1  u(3)
    let vps_max_sub_layers_minus1 = br.read_bits_u8(3)?;
    if vps_max_sub_layers_minus1 + 1 > ctx.num_temporal_layers {
        ctx.num_temporal_layers = vps_max_sub_layers_minus1 + 1;
    }

    // vps_temporal_id_nesting_flag u(1)
    // vps_reserved_0xffff_16bits  u(16)
    br.skip_bits(17)?;

    parse_ptl(&mut br, ctx, vps_max_sub_layers_minus1)?;
    Ok(())
}

// SPS parsing

/// Parse an SPS NALU (including the 2-byte NALU header) into an [`HevcContext`].
pub fn parse_sps(sps: &[u8], ctx: &mut HevcContext) -> ProtocolResult<()> {
    if sps.len() < 2 {
        return Err(ProtocolError::Hevc("SPS too short".into()));
    }

    let rbsp = nal_to_rbsp(&sps[2..]);
    let mut br = BitReader::new(&rbsp);

    // sps_video_parameter_set_id u(4)
    br.skip_bits(4)?;

    // sps_max_sub_layers_minus1 u(3)
    let sps_max_sub_layers_minus1 = br.read_bits_u8(3)?;
    if sps_max_sub_layers_minus1 + 1 > ctx.num_temporal_layers {
        ctx.num_temporal_layers = sps_max_sub_layers_minus1 + 1;
    }

    // sps_temporal_id_nesting_flag u(1)
    ctx.temporal_id_nested = br.read_bit()?;

    parse_ptl(&mut br, ctx, sps_max_sub_layers_minus1)?;

    // sps_seq_parameter_set_id
    br.read_ue()?;

    // chroma_format_idc
    let cf = br.read_ue()?;
    ctx.chroma_format = cf as u8;
    if ctx.chroma_format == 3 {
        // separate_colour_plane_flag
        br.read_bit()?;
    }

    // pic_width_in_luma_samples
    ctx.pic_width_in_luma_samples = br.read_ue()?;
    // pic_height_in_luma_samples
    ctx.pic_height_in_luma_samples = br.read_ue()?;

    // conformance_window_flag
    let conformance_window_flag = br.read_bit()?;
    if conformance_window_flag != 0 {
        br.read_ue()?; // conf_win_left_offset
        br.read_ue()?; // conf_win_right_offset
        br.read_ue()?; // conf_win_top_offset
        br.read_ue()?; // conf_win_bottom_offset
    }

    // bit_depth_luma_minus8
    let bdlm8 = br.read_ue()?;
    ctx.bit_depth_luma_minus8 = bdlm8 as u8;

    // bit_depth_chroma_minus8
    let bdcm8 = br.read_ue()?;
    ctx.bit_depth_chroma_minus8 = bdcm8 as u8;

    // log2_max_pic_order_cnt_lsb_minus4
    br.read_ue()?;

    // sps_sub_layer_ordering_info_present_flag
    let ordering_info_present = br.read_bit()?;
    let start = if ordering_info_present != 0 {
        0
    } else {
        sps_max_sub_layers_minus1
    };
    for _ in start..=sps_max_sub_layers_minus1 {
        br.read_ue()?; // sps_max_dec_pic_buffering_minus1
        br.read_ue()?; // sps_max_num_reorder_pics
        br.read_ue()?; // sps_max_latency_increase_plus1
    }

    // log2_min_luma_coding_block_size_minus3
    br.read_ue()?;
    // log2_diff_max_min_luma_coding_block_size
    br.read_ue()?;
    // log2_min_luma_transform_block_size_minus2
    br.read_ue()?;
    // log2_diff_max_min_luma_transform_block_size
    br.read_ue()?;
    // max_transform_hierarchy_depth_inter
    br.read_ue()?;
    // max_transform_hierarchy_depth_intra
    br.read_ue()?;

    Ok(())
}

// Profile/Tier/Level parsing

fn parse_ptl(
    br: &mut BitReader<'_>,
    ctx: &mut HevcContext,
    max_sub_layers_minus1: u8,
) -> ProtocolResult<()> {
    let general_profile_space = br.read_bits_u8(2)?;
    let general_tier_flag = br.read_bit()?;
    let general_profile_idc = br.read_bits_u8(5)?;
    let general_profile_compatibility_flags = br.read_bits_u32(32)?;
    let general_constraint_indicator_flags = br.read_bits_u64(48)?;
    let general_level_idc = br.read_bits_u8(8)?;

    // Update context with PTL info.
    update_ptl(
        ctx,
        general_profile_space,
        general_tier_flag,
        general_profile_idc,
        general_profile_compatibility_flags,
        general_constraint_indicator_flags,
        general_level_idc,
    );

    if max_sub_layers_minus1 == 0 {
        return Ok(());
    }

    let mut sub_layer_profile_present = vec![0u8; max_sub_layers_minus1 as usize];
    let mut sub_layer_level_present = vec![0u8; max_sub_layers_minus1 as usize];

    for i in 0..max_sub_layers_minus1 as usize {
        sub_layer_profile_present[i] = br.read_bit()?;
        sub_layer_level_present[i] = br.read_bit()?;
    }

    // Reserved bits for remaining sub-layers up to 8.
    if max_sub_layers_minus1 > 0 {
        for _ in max_sub_layers_minus1..8 {
            br.skip_bits(2)?;
        }
    }

    for i in 0..max_sub_layers_minus1 as usize {
        if sub_layer_profile_present[i] != 0 {
            // sub_layer_profile_space + tier_flag + profile_idc [8b]
            // + sub_layer_profile_compatibility_flags [32b]
            // + sub_layer_constraint_indicator [48b] -> total 88 bits
            br.skip_bits(32)?;
            br.skip_bits(32)?;
            br.skip_bits(24)?;
        }
        if sub_layer_level_present[i] != 0 {
            br.skip_bits(8)?;
        }
    }

    Ok(())
}

fn update_ptl(
    ctx: &mut HevcContext,
    profile_space: u8,
    tier_flag: u8,
    profile_idc: u8,
    compat_flags: u32,
    constraint_flags: u64,
    level_idc: u8,
) {
    ctx.general_profile_space = profile_space;

    if tier_flag > ctx.general_tier_flag {
        ctx.general_level_idc = level_idc;
        ctx.general_tier_flag = tier_flag;
    } else if level_idc > ctx.general_level_idc {
        ctx.general_level_idc = level_idc;
    }

    if profile_idc > ctx.general_profile_idc {
        ctx.general_profile_idc = profile_idc;
    }

    ctx.general_profile_compatibility_flags &= compat_flags;
    ctx.general_constraint_indicator_flags &= constraint_flags;
}

// Seq Header (HVCC DecoderConfigurationRecord) parsing

/// HEVC Decoder Configuration Record, parsed from an HVCC seq header.
#[derive(Debug, Clone, Default)]
pub struct DecoderConfigurationRecord {
    pub configuration_version: u8,
    pub general_profile_space: u8,
    pub general_tier_flag: u8,
    pub general_profile_idc: u8,
    pub general_profile_compatibility_flags: u32,
    pub general_constraint_indicator_flags: u64,
    pub general_level_idc: u8,
    pub length_size_minus_one: u8,
    pub num_temporal_layers: u8,
    pub temporal_id_nested: u8,
    pub chroma_format: u8,
    pub bit_depth_luma_minus8: u8,
    pub bit_depth_chroma_minus8: u8,
}

/// Parse VPS, SPS, PPS from an HVCC Seq Header payload (RTMP/FLV).
///
/// The `payload` includes the 5-byte RTMP header (`0x1c 0x00 0x00 0x00 0x00`).
///
/// Returns `(vps, sps, pps)` as owned byte vectors.
pub fn parse_vps_sps_pps_from_seq_header(
    payload: &[u8],
) -> ProtocolResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    if payload.len() < 5 {
        return Err(ProtocolError::Hevc("seq header too short".into()));
    }
    if payload[0] != 0x1c
        || payload[1] != 0x00
        || payload[2] != 0
        || payload[3] != 0
        || payload[4] != 0
    {
        return Err(ProtocolError::Hevc("invalid hevc seq header prefix".into()));
    }
    if payload.len() < 33 {
        return Err(ProtocolError::Hevc("seq header too short for HVCC".into()));
    }

    match parse_vps_sps_pps_from_record(payload) {
        Ok(result) => Ok(result),
        Err(_) => {
            // Fallback: try parsing as AnnexB format embedded in the record.
            parse_vps_sps_pps_annexb_from_record(payload)
        }
    }
}

fn parse_vps_sps_pps_from_record(
    payload: &[u8],
) -> ProtocolResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let mut index = 27;
    if index >= payload.len() {
        return Err(ProtocolError::Hevc("record too short at num_arrays".into()));
    }
    let num_of_arrays = payload[index];
    if num_of_arrays != 3 && num_of_arrays != 4 {
        return Err(ProtocolError::Hevc(format!(
            "expected 3 or 4 arrays, got {}",
            num_of_arrays
        )));
    }
    index += 1;

    // VPS
    if index >= payload.len() || (payload[index] & 0x3F) != NALU_TYPE_VPS {
        return Err(ProtocolError::Hevc("expected VPS array".into()));
    }
    if index + 5 > payload.len() {
        return Err(ProtocolError::Hevc("VPS array header truncated".into()));
    }
    let num_nalus = u16::from_be_bytes([payload[index + 1], payload[index + 2]]) as usize;
    if num_nalus != 1 {
        return Err(ProtocolError::Hevc(format!(
            "expected 1 VPS NALU, got {}",
            num_nalus
        )));
    }
    let vps_len = u16::from_be_bytes([payload[index + 3], payload[index + 4]]) as usize;
    if index + 5 + vps_len > payload.len() {
        return Err(ProtocolError::Hevc("VPS data truncated".into()));
    }
    let vps = payload[index + 5..index + 5 + vps_len].to_vec();
    index += 5 + vps_len;

    // SPS
    if index >= payload.len() || (payload[index] & 0x3F) != NALU_TYPE_SPS {
        return Err(ProtocolError::Hevc("expected SPS array".into()));
    }
    if index + 5 > payload.len() {
        return Err(ProtocolError::Hevc("SPS array header truncated".into()));
    }
    let num_nalus = u16::from_be_bytes([payload[index + 1], payload[index + 2]]) as usize;
    if num_nalus != 1 {
        return Err(ProtocolError::Hevc(format!(
            "expected 1 SPS NALU, got {}",
            num_nalus
        )));
    }
    let sps_len = u16::from_be_bytes([payload[index + 3], payload[index + 4]]) as usize;
    if index + 5 + sps_len > payload.len() {
        return Err(ProtocolError::Hevc("SPS data truncated".into()));
    }
    let sps = payload[index + 5..index + 5 + sps_len].to_vec();
    index += 5 + sps_len;

    // PPS
    if index >= payload.len() || (payload[index] & 0x3F) != NALU_TYPE_PPS {
        return Err(ProtocolError::Hevc("expected PPS array".into()));
    }
    if index + 5 > payload.len() {
        return Err(ProtocolError::Hevc("PPS array header truncated".into()));
    }
    let num_nalus = u16::from_be_bytes([payload[index + 1], payload[index + 2]]) as usize;
    if num_nalus != 1 {
        return Err(ProtocolError::Hevc(format!(
            "expected 1 PPS NALU, got {}",
            num_nalus
        )));
    }
    let pps_len = u16::from_be_bytes([payload[index + 3], payload[index + 4]]) as usize;
    if index + 5 + pps_len > payload.len() {
        return Err(ProtocolError::Hevc("PPS data truncated".into()));
    }
    let pps = payload[index + 5..index + 5 + pps_len].to_vec();

    Ok((vps, sps, pps))
}

/// Fallback: try to extract VPS/SPS/PPS from AnnexB data embedded in the record.
fn parse_vps_sps_pps_annexb_from_record(
    payload: &[u8],
) -> ProtocolResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let start_code = &NALU_START_CODE4;
    let mut vps: Option<Vec<u8>> = None;
    let mut sps: Option<Vec<u8>> = None;
    let mut pps: Option<Vec<u8>> = None;

    let mut i = 0;
    while i + 4 < payload.len() {
        if let Some(pos) = find_pattern(&payload[i..], start_code) {
            i += pos;
            let nal_start = i + 4;
            // Find the next start code or end of data.
            let nal_end = if let Some(next) = find_pattern(&payload[nal_start..], start_code) {
                nal_start + next
            } else {
                payload.len()
            };
            if nal_start < nal_end && nal_start < payload.len() {
                let nal = &payload[nal_start..nal_end];
                let typ = parse_nalu_type(nal[0]);
                match typ {
                    NALU_TYPE_VPS => vps = Some(nal.to_vec()),
                    NALU_TYPE_SPS => sps = Some(nal.to_vec()),
                    NALU_TYPE_PPS => pps = Some(nal.to_vec()),
                    _ => {}
                }
            }
            i = nal_end;
        } else {
            break;
        }
    }

    match (vps, sps, pps) {
        (Some(v), Some(s), Some(p)) => Ok((v, s, p)),
        _ => Err(ProtocolError::Hevc(
            "failed to parse VPS/SPS/PPS from annexb fallback".into(),
        )),
    }
}

/// Simple pattern search helper.
fn find_pattern(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

// Seq Header conversion to AnnexB

/// Convert an HVCC Seq Header to AnnexB format (VPS + SPS + PPS with 4-byte start codes).
pub fn vps_sps_pps_seq_header_to_annexb(payload: &[u8]) -> ProtocolResult<Vec<u8>> {
    let (vps, sps, pps) = parse_vps_sps_pps_from_seq_header(payload)?;
    let mut ret = Vec::with_capacity(4 * 3 + vps.len() + sps.len() + pps.len());
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(&vps);
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(&sps);
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(&pps);
    Ok(ret)
}

/// Build AnnexB from raw VPS, SPS, PPS NALUs.
pub fn build_vps_sps_pps_to_annexb(vps: &[u8], sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut ret = Vec::with_capacity(4 * 3 + vps.len() + sps.len() + pps.len());
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(vps);
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(sps);
    ret.extend_from_slice(&NALU_START_CODE4);
    ret.extend_from_slice(pps);
    ret
}

// Build Seq Header from VPS/SPS/PPS

/// Build an HVCC Seq Header from raw VPS, SPS, and PPS NALUs.
///
/// Returns the complete payload including the 5-byte RTMP header prefix.
pub fn build_seq_header_from_vps_sps_pps(
    vps: &[u8],
    sps: &[u8],
    pps: &[u8],
) -> ProtocolResult<Vec<u8>> {
    let mut ctx = HevcContext::new();
    parse_vps(vps, &mut ctx)?;
    parse_sps(sps, &mut ctx)?;

    let mut sh = vec![0u8; 43 + vps.len() + sps.len() + pps.len()];
    sh[0] = 0x1c;
    sh[1] = 0x00;
    sh[2] = 0x00;
    sh[3] = 0x00;
    sh[4] = 0x00;

    // configurationVersion
    sh[5] = 0x01;

    // general_profile_space(2) | general_tier_flag(1) | general_profile_idc(5)
    sh[6] = (ctx.general_profile_space << 6)
        | (ctx.general_tier_flag << 5)
        | ctx.general_profile_idc;

    // general_profile_compatibility_flags (32 bits)
    let compat = ctx.general_profile_compatibility_flags.to_be_bytes();
    sh[7..11].copy_from_slice(&compat);

    // general_constraint_indicator_flags (48 bits)
    let constraint_hi = (ctx.general_constraint_indicator_flags >> 16) as u32;
    let constraint_lo = ctx.general_constraint_indicator_flags as u16;
    sh[11..15].copy_from_slice(&constraint_hi.to_be_bytes());
    sh[15..17].copy_from_slice(&constraint_lo.to_be_bytes());

    // general_level_idc
    sh[17] = ctx.general_level_idc;

    // min_spatial_segmentation_idc (reserved + 0)
    sh[18] = 0xF0;
    sh[19] = 0x00;

    // parallelismType (reserved)
    sh[20] = 0xFC;

    // chromaFormat | reserved
    sh[21] = ctx.chroma_format | 0xFC;

    // bitDepthLumaMinus8 | reserved
    sh[22] = ctx.bit_depth_luma_minus8 | 0xF8;

    // bitDepthChromaMinus8 | reserved
    sh[23] = ctx.bit_depth_chroma_minus8 | 0xF8;

    // avgFrameRate
    sh[24] = 0x00;
    sh[25] = 0x00;

    // constantFrameRate(2) | numTemporalLayers(3) | temporalIdNested(1) | lengthSizeMinusOne(2)
    sh[26] = (ctx.num_temporal_layers << 3)
        | (ctx.temporal_id_nested << 2)
        | ctx.length_size_minus_one;

    // numOfArrays = 3
    sh[27] = 0x03;

    let mut i = 28;

    // VPS array
    sh[i] = NALU_TYPE_VPS;
    sh[i + 1..i + 3].copy_from_slice(&1u16.to_be_bytes()); // numNalus
    sh[i + 3..i + 5].copy_from_slice(&(vps.len() as u16).to_be_bytes());
    i += 5;
    sh[i..i + vps.len()].copy_from_slice(vps);
    i += vps.len();

    // SPS array
    sh[i] = NALU_TYPE_SPS;
    sh[i + 1..i + 3].copy_from_slice(&1u16.to_be_bytes());
    sh[i + 3..i + 5].copy_from_slice(&(sps.len() as u16).to_be_bytes());
    i += 5;
    sh[i..i + sps.len()].copy_from_slice(sps);
    i += sps.len();

    // PPS array
    sh[i] = NALU_TYPE_PPS;
    sh[i + 1..i + 3].copy_from_slice(&1u16.to_be_bytes());
    sh[i + 3..i + 5].copy_from_slice(&(pps.len() as u16).to_be_bytes());
    i += 5;
    sh[i..i + pps.len()].copy_from_slice(pps);

    Ok(sh)
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_nalu_type() {
        // VPS: 0x40 = 0100_0000, (0x40 & 0x7E) >> 1 = 0x20 = 32
        assert_eq!(parse_nalu_type(0x40), NALU_TYPE_VPS);
        // SPS: 0x42 = 0100_0010, (0x42 & 0x7E) >> 1 = 0x21 = 33
        assert_eq!(parse_nalu_type(0x42), NALU_TYPE_SPS);
        // PPS: 0x44 = 0100_0100, (0x44 & 0x7E) >> 1 = 0x22 = 34
        assert_eq!(parse_nalu_type(0x44), NALU_TYPE_PPS);
        // IDR: 0x26 = 0010_0110, (0x26 & 0x7E) >> 1 = 0x13 = 19
        assert_eq!(parse_nalu_type(0x26), NALU_TYPE_SLICE_IDR);
    }

    #[test]
    fn test_is_irap() {
        assert!(is_irap_nalu(NALU_TYPE_SLICE_IDR));
        assert!(is_irap_nalu(NALU_TYPE_SLICE_IDR_N_LP));
        assert!(is_irap_nalu(NALU_TYPE_SLICE_CRA_NUT));
        assert!(is_irap_nalu(NALU_TYPE_SLICE_BLA_W_LP));
        assert!(!is_irap_nalu(NALU_TYPE_SLICE_TRAIL_R));
        assert!(!is_irap_nalu(NALU_TYPE_VPS));
    }

    #[test]
    fn test_nalu_type_readable() {
        assert_eq!(parse_nalu_type_readable(0x40), "VPS");
        assert_eq!(parse_nalu_type_readable(0x42), "SPS");
        assert_eq!(parse_nalu_type_readable(0x44), "PPS");
        assert_eq!(parse_nalu_type_readable(0x26), "IDR");
    }

    #[test]
    fn test_nal_to_rbsp() {
        let nal = vec![0x00, 0x00, 0x03, 0x01, 0x00, 0x00, 0x03, 0x02];
        let rbsp = nal_to_rbsp(&nal);
        assert_eq!(rbsp, vec![0x00, 0x00, 0x01, 0x00, 0x00, 0x02]);
    }

    #[test]
    fn test_build_vps_sps_pps_to_annexb() {
        let vps = vec![0x40, 0x01, 0x0C];
        let sps = vec![0x42, 0x01, 0x01];
        let pps = vec![0x44, 0x01, 0xC0];
        let annexb = build_vps_sps_pps_to_annexb(&vps, &sps, &pps);
        assert_eq!(
            annexb,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x40, 0x01, 0x0C, 0x00, 0x00, 0x00, 0x01, 0x42, 0x01,
                0x01, 0x00, 0x00, 0x00, 0x01, 0x44, 0x01, 0xC0,
            ]
        );
    }
}
