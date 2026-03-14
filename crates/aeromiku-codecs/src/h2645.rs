// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! Shared H.264/H.265 NALU iteration utilities.
//!
//! Provides codec-agnostic functions for walking AVCC and AnnexB NALU streams,
//! joining NALUs in AVCC format, and dispatching seq header conversion.

use aeromiku_core::error::{ProtocolError, ProtocolResult};

/// 4-byte NALU start code `00 00 00 01`.
pub const NALU_START_CODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

// Re-exported NALU type constants (H.264)

pub const H264_NALU_TYPE_SLICE: u8 = crate::avc::NALU_TYPE_SLICE;
pub const H264_NALU_TYPE_IDR_SLICE: u8 = crate::avc::NALU_TYPE_IDR_SLICE;
pub const H264_NALU_TYPE_SEI: u8 = crate::avc::NALU_TYPE_SEI;
pub const H264_NALU_TYPE_SPS: u8 = crate::avc::NALU_TYPE_SPS;
pub const H264_NALU_TYPE_PPS: u8 = crate::avc::NALU_TYPE_PPS;
pub const H264_NALU_TYPE_AUD: u8 = crate::avc::NALU_TYPE_AUD;
pub const H264_NALU_TYPE_FD: u8 = crate::avc::NALU_TYPE_FD;

// Re-exported NALU type constants (H.265)

pub const H265_NALU_TYPE_SLICE_TRAIL_N: u8 = crate::hevc::NALU_TYPE_SLICE_TRAIL_N;
pub const H265_NALU_TYPE_SLICE_TRAIL_R: u8 = crate::hevc::NALU_TYPE_SLICE_TRAIL_R;
pub const H265_NALU_TYPE_SLICE_TSA_N: u8 = crate::hevc::NALU_TYPE_SLICE_TSA_N;
pub const H265_NALU_TYPE_SLICE_TSA_R: u8 = crate::hevc::NALU_TYPE_SLICE_TSA_R;
pub const H265_NALU_TYPE_SLICE_STSA_N: u8 = crate::hevc::NALU_TYPE_SLICE_STSA_N;
pub const H265_NALU_TYPE_SLICE_STSA_R: u8 = crate::hevc::NALU_TYPE_SLICE_STSA_R;
pub const H265_NALU_TYPE_SLICE_RADL_N: u8 = crate::hevc::NALU_TYPE_SLICE_RADL_N;
pub const H265_NALU_TYPE_SLICE_RADL_R: u8 = crate::hevc::NALU_TYPE_SLICE_RADL_R;
pub const H265_NALU_TYPE_SLICE_RASL_N: u8 = crate::hevc::NALU_TYPE_SLICE_RASL_N;
pub const H265_NALU_TYPE_SLICE_RASL_R: u8 = crate::hevc::NALU_TYPE_SLICE_RASL_R;

pub const H265_NALU_TYPE_SLICE_BLA_W_LP: u8 = crate::hevc::NALU_TYPE_SLICE_BLA_W_LP;
pub const H265_NALU_TYPE_SLICE_BLA_W_RADL: u8 = crate::hevc::NALU_TYPE_SLICE_BLA_W_RADL;
pub const H265_NALU_TYPE_SLICE_BLA_N_LP: u8 = crate::hevc::NALU_TYPE_SLICE_BLA_N_LP;
pub const H265_NALU_TYPE_SLICE_IDR: u8 = crate::hevc::NALU_TYPE_SLICE_IDR;
pub const H265_NALU_TYPE_SLICE_IDR_N_LP: u8 = crate::hevc::NALU_TYPE_SLICE_IDR_N_LP;
pub const H265_NALU_TYPE_SLICE_CRA_NUT: u8 = crate::hevc::NALU_TYPE_SLICE_CRA_NUT;
pub const H265_NALU_TYPE_SLICE_RSV_IRAP_VCL22: u8 =
    crate::hevc::NALU_TYPE_SLICE_RSV_IRAP_VCL22;
pub const H265_NALU_TYPE_SLICE_RSV_IRAP_VCL23: u8 =
    crate::hevc::NALU_TYPE_SLICE_RSV_IRAP_VCL23;

pub const H265_NALU_TYPE_VPS: u8 = crate::hevc::NALU_TYPE_VPS;
pub const H265_NALU_TYPE_SPS: u8 = crate::hevc::NALU_TYPE_SPS;
pub const H265_NALU_TYPE_PPS: u8 = crate::hevc::NALU_TYPE_PPS;
pub const H265_NALU_TYPE_AUD: u8 = crate::hevc::NALU_TYPE_AUD;
pub const H265_NALU_TYPE_SEI: u8 = crate::hevc::NALU_TYPE_SEI;
pub const H265_NALU_TYPE_SEI_SUFFIX: u8 = crate::hevc::NALU_TYPE_SEI_SUFFIX;

// AVCC iteration (length-prefixed NALUs)

/// Iterate over AVCC-formatted NALUs (4-byte big-endian length prefix).
///
/// This is a thin wrapper around [`crate::avc::iterate_nalu_avcc`] and works
/// for both H.264 and H.265 streams.
pub fn iterate_nalu_avcc<F>(nals: &[u8], handler: F) -> ProtocolResult<()>
where
    F: FnMut(&[u8]),
{
    crate::avc::iterate_nalu_avcc(nals, handler)
}

/// Iterate over AVCC-formatted NALUs with a configurable length prefix size.
///
/// `length_size` is typically 4, but can be 1, 2, or 3 as specified in the
/// DecoderConfigurationRecord's `lengthSizeMinusOne + 1` field.
pub fn iterate_nalu_avcc_with_length_size<F>(
    data: &[u8],
    length_size: usize,
    mut handler: F,
) -> ProtocolResult<()>
where
    F: FnMut(&[u8]),
{
    let mut offset = 0;
    while offset + length_size <= data.len() {
        let nalu_len = match length_size {
            1 => data[offset] as usize,
            2 => u16::from_be_bytes([data[offset], data[offset + 1]]) as usize,
            3 => {
                ((data[offset] as usize) << 16)
                    | ((data[offset + 1] as usize) << 8)
                    | (data[offset + 2] as usize)
            }
            4 => u32::from_be_bytes([
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ]) as usize,
            _ => {
                return Err(ProtocolError::Avc(format!(
                    "invalid avcc length size: {}",
                    length_size
                )));
            }
        };
        offset += length_size;

        if offset + nalu_len > data.len() {
            return Err(ProtocolError::Avc(
                "avcc: nalu length exceeds buffer".into(),
            ));
        }

        if nalu_len > 0 {
            handler(&data[offset..offset + nalu_len]);
        }
        offset += nalu_len;
    }
    Ok(())
}

// AnnexB start code iteration

/// Find the first NALU start code starting from position `start`.
///
/// Returns `Some((pos, length))` where `pos` is the start code position
/// and `length` is 3 or 4. Returns `None` if not found.
///
/// This delegates to [`crate::avc::find_nalu_start_code`].
pub fn find_nalu_start_code(nalu: &[u8], start: usize) -> Option<(usize, usize)> {
    crate::avc::find_nalu_start_code(nalu, start)
}

/// Iterate over AnnexB-formatted NALUs (start-code separated).
///
/// Works for both H.264 and H.265 streams.
pub fn iterate_nalu_start_code<F>(nals: &[u8], handler: F) -> ProtocolResult<()>
where
    F: FnMut(&[u8]),
{
    crate::avc::iterate_nalu_annexb(nals, handler)
}

// NALU type parsing (codec-aware)

/// Parse the NALU type from the first byte, dispatching based on codec.
pub fn parse_nalu_type(is_h264: bool, v: u8) -> u8 {
    if is_h264 {
        crate::avc::parse_nalu_type(v)
    } else {
        crate::hevc::parse_nalu_type(v)
    }
}

/// Check if an H.265 NALU type is an IRAP (keyframe).
pub fn h265_is_irap_nalu(typ: u8) -> bool {
    crate::hevc::is_irap_nalu(typ)
}

// Join NALUs into AVCC format

/// Join multiple NALUs into AVCC format, each prefixed with a 4-byte big-endian length.
pub fn join_nalu_avcc(nalu_list: &[&[u8]]) -> Vec<u8> {
    if nalu_list.is_empty() {
        return Vec::new();
    }
    let total_len: usize = nalu_list.iter().map(|n| 4 + n.len()).sum();
    let mut ret = Vec::with_capacity(total_len);
    for item in nalu_list {
        let len_bytes = (item.len() as u32).to_be_bytes();
        ret.extend_from_slice(&len_bytes);
        ret.extend_from_slice(item);
    }
    ret
}

/// Join multiple owned NALUs into AVCC format.
pub fn join_nalu_avcc_owned(nalu_list: &[Vec<u8>]) -> Vec<u8> {
    if nalu_list.is_empty() {
        return Vec::new();
    }
    let total_len: usize = nalu_list.iter().map(|n| 4 + n.len()).sum();
    let mut ret = Vec::with_capacity(total_len);
    for item in nalu_list {
        let len_bytes = (item.len() as u32).to_be_bytes();
        ret.extend_from_slice(&len_bytes);
        ret.extend_from_slice(item);
    }
    ret
}

// Seq Header to AnnexB dispatcher

/// Convert an RTMP/FLV seq header payload to AnnexB format.
///
/// Dispatches to the appropriate codec-specific function based on `is_h264`.
pub fn seq_header_to_annexb(is_h264: bool, payload: &[u8]) -> ProtocolResult<Vec<u8>> {
    if is_h264 {
        crate::avc::sps_pps_seq_header_to_annexb(payload)
    } else {
        crate::hevc::vps_sps_pps_seq_header_to_annexb(payload)
    }
}

// AVCC to AnnexB conversion

/// Convert AVCC-formatted NALUs to AnnexB format (with 4-byte start codes).
pub fn avcc_to_annexb(data: &[u8]) -> ProtocolResult<Vec<u8>> {
    crate::avc::avcc_to_annexb(data)
}

/// Convert AVCC-formatted NALUs to AnnexB with a configurable length size.
pub fn avcc_to_annexb_with_length_size(
    data: &[u8],
    length_size: usize,
) -> ProtocolResult<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len());
    iterate_nalu_avcc_with_length_size(data, length_size, |nalu| {
        out.extend_from_slice(&NALU_START_CODE4);
        out.extend_from_slice(nalu);
    })?;
    Ok(out)
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_join_nalu_avcc() {
        let nalu1: &[u8] = &[0x67, 0x42];
        let nalu2: &[u8] = &[0x68, 0xCE];
        let result = join_nalu_avcc(&[nalu1, nalu2]);
        assert_eq!(
            result,
            vec![0x00, 0x00, 0x00, 0x02, 0x67, 0x42, 0x00, 0x00, 0x00, 0x02, 0x68, 0xCE]
        );
    }

    #[test]
    fn test_join_nalu_avcc_empty() {
        let result = join_nalu_avcc(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_iterate_nalu_avcc() {
        let data = vec![
            0x00, 0x00, 0x00, 0x02, 0x67, 0x42, 0x00, 0x00, 0x00, 0x02, 0x68, 0xCE,
        ];
        let mut nalus: Vec<Vec<u8>> = Vec::new();
        iterate_nalu_avcc(&data, |nalu| {
            nalus.push(nalu.to_vec());
        })
        .unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], vec![0x67, 0x42]);
        assert_eq!(nalus[1], vec![0x68, 0xCE]);
    }

    #[test]
    fn test_iterate_nalu_avcc_with_length_size_2() {
        // 2-byte length prefix
        let data = vec![0x00, 0x02, 0x67, 0x42, 0x00, 0x02, 0x68, 0xCE];
        let mut nalus: Vec<Vec<u8>> = Vec::new();
        iterate_nalu_avcc_with_length_size(&data, 2, |nalu| {
            nalus.push(nalu.to_vec());
        })
        .unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], vec![0x67, 0x42]);
        assert_eq!(nalus[1], vec![0x68, 0xCE]);
    }

    #[test]
    fn test_iterate_nalu_start_code() {
        let mut data = Vec::new();
        data.extend_from_slice(&NALU_START_CODE4);
        data.extend_from_slice(&[0x67, 0x42, 0x00, 0x1e]);
        data.extend_from_slice(&NALU_START_CODE4);
        data.extend_from_slice(&[0x68, 0xce, 0x38, 0x80]);

        let mut nalus: Vec<Vec<u8>> = Vec::new();
        iterate_nalu_start_code(&data, |nalu| {
            nalus.push(nalu.to_vec());
        })
        .unwrap();
        assert_eq!(nalus.len(), 2);
        assert_eq!(nalus[0], &[0x67, 0x42, 0x00, 0x1e]);
        assert_eq!(nalus[1], &[0x68, 0xce, 0x38, 0x80]);
    }

    #[test]
    fn test_parse_nalu_type_h264() {
        assert_eq!(parse_nalu_type(true, 0x67), 7); // SPS
        assert_eq!(parse_nalu_type(true, 0x65), 5); // IDR
    }

    #[test]
    fn test_parse_nalu_type_h265() {
        assert_eq!(parse_nalu_type(false, 0x40), 32); // VPS
        assert_eq!(parse_nalu_type(false, 0x42), 33); // SPS
    }

    #[test]
    fn test_avcc_to_annexb() {
        let avcc = vec![
            0x00, 0x00, 0x00, 0x02, 0x67, 0x42, 0x00, 0x00, 0x00, 0x02, 0x68, 0xCE,
        ];
        let annexb = avcc_to_annexb(&avcc).unwrap();
        assert_eq!(
            annexb,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x00, 0x00, 0x01, 0x68, 0xCE
            ]
        );
    }
}
