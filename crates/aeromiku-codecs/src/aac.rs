// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! AAC codec support: AudioSpecificConfig (ASC), ADTS header generation/parsing,
//! and sampling frequency table.

use aeromiku_core::error::{ProtocolError, ProtocolResult};

// Constants

/// Length of a fixed ADTS header (7 bytes, no CRC).
pub const ADTS_HEADER_LEN: usize = 7;

/// Minimum length of an AudioSpecificConfig (2 bytes).
const MIN_ASC_LENGTH: usize = 2;

// Sampling frequency index constants.
pub const ASC_SAMPLING_FREQUENCY_INDEX_96000: u8 = 0;
pub const ASC_SAMPLING_FREQUENCY_INDEX_88200: u8 = 1;
pub const ASC_SAMPLING_FREQUENCY_INDEX_64000: u8 = 2;
pub const ASC_SAMPLING_FREQUENCY_INDEX_48000: u8 = 3;
pub const ASC_SAMPLING_FREQUENCY_INDEX_44100: u8 = 4;
pub const ASC_SAMPLING_FREQUENCY_INDEX_32000: u8 = 5;
pub const ASC_SAMPLING_FREQUENCY_INDEX_24000: u8 = 6;
pub const ASC_SAMPLING_FREQUENCY_INDEX_22050: u8 = 7;
pub const ASC_SAMPLING_FREQUENCY_INDEX_16000: u8 = 8;
pub const ASC_SAMPLING_FREQUENCY_INDEX_12000: u8 = 9;
pub const ASC_SAMPLING_FREQUENCY_INDEX_11025: u8 = 10;
pub const ASC_SAMPLING_FREQUENCY_INDEX_8000: u8 = 11;
pub const ASC_SAMPLING_FREQUENCY_INDEX_7350: u8 = 12;

/// Lookup table mapping `sampling_frequency_index` to Hz.
pub const SAMPLING_FREQUENCIES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

// AscContext

/// AudioSpecificConfig context.
///
/// Reference: ISO/IEC 14496-3
///   - Section 1.6.2.1 AudioSpecificConfig (page 33/110)
///   - Section 1.5.1.1 Audio Object type definition (page 23/110)
///   - Section 1.6.3.3 samplingFrequencyIndex (page 35/110)
///   - Section 1.6.3.4 channelConfiguration
///
/// Layout (bit fields):
/// ```text
/// audio_object_type      [5 bits]  1=AAC-MAIN, 2=AAC-LC, ...
/// samplingFrequencyIndex [4 bits]  0=96000 .. 12=7350
/// channelConfiguration   [4 bits]  1=center, 2=stereo, ...
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AscContext {
    /// 5-bit audio object type.
    pub audio_object_type: u8,
    /// 4-bit sampling frequency index (0..12).
    pub sampling_frequency_index: u8,
    /// 4-bit channel configuration.
    pub channel_configuration: u8,
}

impl AscContext {
    /// Parse an AudioSpecificConfig from raw bytes (at least 2 bytes).
    ///
    /// If the source is an RTMP/FLV message/tag, strip the 2-byte Seq Header
    /// prefix first.
    pub fn parse(data: &[u8]) -> ProtocolResult<Self> {
        if data.len() < MIN_ASC_LENGTH {
            return Err(ProtocolError::Aac("ASC too short".into()));
        }
        // Bit layout: [aaaaa bbb b][cccc dddd]
        //   a = audio_object_type (5 bits)
        //   b = sampling_frequency_index (4 bits)
        //   c = channel_configuration (4 bits)
        //   d = (unused)
        let audio_object_type = (data[0] >> 3) & 0x1F;
        let sampling_frequency_index = ((data[0] & 0x07) << 1) | ((data[1] >> 7) & 0x01);
        let channel_configuration = (data[1] >> 3) & 0x0F;

        Ok(Self {
            audio_object_type,
            sampling_frequency_index,
            channel_configuration,
        })
    }

    /// Serialize this ASC to a 2-byte representation.
    pub fn to_bytes(&self) -> [u8; 2] {
        let b0 = (self.audio_object_type << 3) | (self.sampling_frequency_index >> 1);
        let b1 =
            ((self.sampling_frequency_index & 0x01) << 7) | (self.channel_configuration << 3);
        [b0, b1]
    }

    /// Return the sampling frequency in Hz for this ASC's `sampling_frequency_index`.
    pub fn sampling_frequency(&self) -> ProtocolResult<u32> {
        let idx = self.sampling_frequency_index as usize;
        if idx < SAMPLING_FREQUENCIES.len() {
            Ok(SAMPLING_FREQUENCIES[idx])
        } else {
            Err(ProtocolError::AacSamplingFrequencyIndex(
                self.sampling_frequency_index,
            ))
        }
    }

    /// Generate a 7-byte ADTS header for a raw AAC frame of `aac_frame_len` bytes.
    ///
    /// The returned header's `aac_frame_length` field includes the 7-byte header itself.
    pub fn pack_adts_header(&self, aac_frame_len: usize) -> [u8; ADTS_HEADER_LEN] {
        make_adts_header(self, aac_frame_len)
    }
}

// ADTS header generation

/// Build a 7-byte ADTS header from an [`AscContext`] and a raw AAC frame length.
///
/// Reference: ISO/IEC 14496-3
///   - 1.A.2.2.1 Fixed Header of ADTS (page 75/110)
///   - 1.A.2.2.2 Variable Header of ADTS (page 76/110)
///
/// Layout:
/// ```text
/// Syncword                 [12b] 0xFFF
/// ID                       [1b]  0=MPEG-4
/// Layer                    [2b]  0
/// protection_absent        [1b]  1=no CRC
/// Profile_ObjectType       [2b]  audio_object_type - 1
/// sampling_frequency_index [4b]
/// private_bit              [1b]  0
/// channel_configuration    [3b]
/// origin/copy              [1b]  0
/// home                     [1b]  0
/// copyright_id_bit         [1b]  0
/// copyright_id_start       [1b]  0
/// aac_frame_length         [13b] aac_frame_len + 7
/// adts_buffer_fullness     [11b] 0x7FF (VBR)
/// no_raw_data_blocks       [2b]  0
/// ```
pub fn make_adts_header(asc: &AscContext, aac_frame_len: usize) -> [u8; ADTS_HEADER_LEN] {
    let frame_len = (ADTS_HEADER_LEN + aac_frame_len) as u16;
    let profile = asc.audio_object_type.wrapping_sub(1);

    let mut h = [0u8; ADTS_HEADER_LEN];
    // Syncword [12 bits] = 0xFFF, ID=0, Layer=0, protection_absent=1
    h[0] = 0xFF;
    h[1] = 0xF1;
    // Profile [2b] | sampling_frequency_index [4b] | private_bit [1b] | channel_config MSB [1b]
    h[2] = ((profile & 0x03) << 6)
        | ((asc.sampling_frequency_index & 0x0F) << 2)
        | ((asc.channel_configuration >> 2) & 0x01);
    // channel_config lower 2 bits [2b] | origin/copy/home/copyright [2b=0] | frame_len MSB [2b]
    h[3] = ((asc.channel_configuration & 0x03) << 6) | ((frame_len >> 11) as u8 & 0x03);
    // frame_len middle 8 bits
    h[4] = (frame_len >> 3) as u8;
    // frame_len lower 3 bits [3b] | adts_buffer_fullness MSB [5b] (0x1F = top 5 of 0x7FF)
    h[5] = ((frame_len & 0x07) as u8) << 5 | 0x1F;
    // adts_buffer_fullness lower 6 bits [6b] = 0x3F | no_raw_data_blocks [2b] = 0 -> 0xFC
    h[6] = 0xFC;
    h
}

// AdtsHeaderContext

/// Parsed ADTS header context.
#[derive(Debug, Clone, Default)]
pub struct AdtsHeaderContext {
    /// The ASC fields extracted from the ADTS header.
    pub asc_ctx: AscContext,
    /// The `aac_frame_length` field (includes the 7-byte header itself).
    pub adts_length: u16,
}

impl AdtsHeaderContext {
    /// Parse a 7-byte ADTS header.
    pub fn parse(adts_header: &[u8]) -> ProtocolResult<Self> {
        if adts_header.len() < ADTS_HEADER_LEN {
            return Err(ProtocolError::Aac(format!(
                "adts header too short: need {}, got {}",
                ADTS_HEADER_LEN,
                adts_header.len()
            )));
        }

        // byte 2: Profile [2b]
        let profile = (adts_header[2] >> 6) & 0x03;
        let audio_object_type = profile + 1;
        // byte 2: sampling_frequency_index [4b]
        let sampling_frequency_index = (adts_header[2] >> 2) & 0x0F;
        // byte 2 bit 0: channel_config MSB, byte 3 bits 7-6: channel_config lower 2 bits
        let channel_configuration =
            ((adts_header[2] & 0x01) << 2) | ((adts_header[3] >> 6) & 0x03);

        // aac_frame_length [13 bits] across bytes 3-5
        let adts_length = (u16::from(adts_header[3] & 0x03) << 11)
            | (u16::from(adts_header[4]) << 3)
            | (u16::from(adts_header[5]) >> 5);

        Ok(Self {
            asc_ctx: AscContext {
                audio_object_type,
                sampling_frequency_index,
                channel_configuration,
            },
            adts_length,
        })
    }
}

/// Build a 2-byte ASC from a 7-byte ADTS header.
pub fn make_asc_from_adts_header(adts_header: &[u8]) -> ProtocolResult<[u8; 2]> {
    let ctx = AdtsHeaderContext::parse(adts_header)?;
    Ok(ctx.asc_ctx.to_bytes())
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asc_roundtrip() {
        // AAC-LC, 44100 Hz, stereo
        let asc = AscContext {
            audio_object_type: 2,
            sampling_frequency_index: ASC_SAMPLING_FREQUENCY_INDEX_44100,
            channel_configuration: 2,
        };
        let packed = asc.to_bytes();
        let unpacked = AscContext::parse(&packed).unwrap();
        assert_eq!(asc, unpacked);
    }

    #[test]
    fn test_asc_parse_known() {
        // 0x12 0x10 -> binary: 00010010 00010000
        // audio_object_type = 00010 = 2 (AAC-LC)
        // sampling_freq_idx = 0100 = 4  (44100)
        // channel_config    = 0010 = 2  (stereo)
        let raw = [0x12u8, 0x10];
        let ctx = AscContext::parse(&raw).unwrap();
        assert_eq!(ctx.audio_object_type, 2);
        assert_eq!(ctx.sampling_frequency_index, 4);
        assert_eq!(ctx.channel_configuration, 2);
    }

    #[test]
    fn test_sampling_frequency() {
        let asc = AscContext {
            audio_object_type: 2,
            sampling_frequency_index: ASC_SAMPLING_FREQUENCY_INDEX_48000,
            channel_configuration: 2,
        };
        assert_eq!(asc.sampling_frequency().unwrap(), 48000);
    }

    #[test]
    fn test_adts_header_roundtrip() {
        let asc = AscContext {
            audio_object_type: 2,
            sampling_frequency_index: ASC_SAMPLING_FREQUENCY_INDEX_44100,
            channel_configuration: 2,
        };
        let frame_len = 100;
        let header = asc.pack_adts_header(frame_len);
        assert_eq!(header.len(), ADTS_HEADER_LEN);

        // Parse it back
        let ctx = AdtsHeaderContext::parse(&header).unwrap();
        assert_eq!(ctx.asc_ctx.audio_object_type, 2);
        assert_eq!(
            ctx.asc_ctx.sampling_frequency_index,
            ASC_SAMPLING_FREQUENCY_INDEX_44100
        );
        assert_eq!(ctx.asc_ctx.channel_configuration, 2);
        assert_eq!(ctx.adts_length, (frame_len + ADTS_HEADER_LEN) as u16);
    }

    #[test]
    fn test_make_asc_from_adts() {
        let asc = AscContext {
            audio_object_type: 2,
            sampling_frequency_index: ASC_SAMPLING_FREQUENCY_INDEX_44100,
            channel_configuration: 2,
        };
        let header = asc.pack_adts_header(256);
        let asc_bytes = make_asc_from_adts_header(&header).unwrap();
        let recovered = AscContext::parse(&asc_bytes).unwrap();
        assert_eq!(recovered, asc);
    }

    #[test]
    fn test_asc_too_short() {
        assert!(AscContext::parse(&[0x12]).is_err());
    }

    #[test]
    fn test_invalid_sampling_frequency_index() {
        let asc = AscContext {
            audio_object_type: 2,
            sampling_frequency_index: 15,
            channel_configuration: 2,
        };
        assert!(asc.sampling_frequency().is_err());
    }
}
