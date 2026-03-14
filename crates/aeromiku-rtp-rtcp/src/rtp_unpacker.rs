// RTP unpacker infrastructure for reassembling frames from RTP packets.
//
// This module provides:
// - `RtpUnpacker` trait: the main abstraction for feeding RTP packets and
//   receiving assembled payloads.
// - `RtpPacketList`: an ordered linked list of RTP packets sorted by
//   sequence number, with wrap-around handling.
// - `RtpUnpackContainer`: a generic container that buffers incoming RTP
//   packets in order and delegates frame assembly to a protocol-specific
//   `RtpUnpackerProtocol` implementation.

use bytes::{Bytes, BytesMut};

use crate::rtp::{compare_seq, sub_seq, RtpPacket};

// Trait: RtpUnpacker

/// Trait for components that accept RTP packets and produce assembled payloads.
///
/// Implementations buffer incoming packets, handle reordering and sequence
/// number wrap-around, and emit complete frames/access units.
pub trait RtpUnpacker {
    /// Feed an incoming RTP packet into the unpacker.
    ///
    /// Returns `Some(payload)` when a complete frame has been assembled,
    /// `None` otherwise. Some implementations may return payloads via a
    /// callback instead; in those cases this always returns `None`.
    fn feed(&mut self, pkt: RtpPacket) -> Option<Bytes>;
}

// RtpPacketList -- ordered list of RTP packets

struct RtpPacketListItem {
    packet: RtpPacket,
    next: Option<Box<RtpPacketListItem>>,
}

/// An ordered linked list of `RtpPacket`s, sorted by sequence number
/// (ascending, with wrap-around handling).
///
/// This mirrors the Go `RtpPacketList`.
pub struct RtpPacketList {
    /// Sentinel head node. The first real packet is at `head.next`.
    head: RtpPacketListItem,
    /// Number of packets currently in the list.
    size: usize,
    /// Whether we have established a "done" sequence number.
    done_seq_flag: bool,
    /// The last fully-processed sequence number.
    done_seq: u16,
    /// Maximum number of buffered packets before forced flush/discard.
    max_size: usize,
}

impl RtpPacketList {
    /// Create a new packet list with the given maximum buffered size.
    pub fn new(max_size: usize) -> Self {
        RtpPacketList {
            head: RtpPacketListItem {
                packet: RtpPacket {
                    header: Default::default(),
                    payload: Bytes::new(),
                },
                next: None,
            },
            size: 0,
            done_seq_flag: false,
            done_seq: 0,
            max_size,
        }
    }

    /// Returns whether a given sequence number is stale (already processed).
    pub fn is_stale(&self, seq: u16) -> bool {
        if !self.done_seq_flag {
            return false;
        }
        compare_seq(seq, self.done_seq) <= 0
    }

    /// Insert a packet into the list, maintaining ascending sequence order.
    /// Duplicate sequence numbers are silently ignored.
    pub fn insert(&mut self, pkt: RtpPacket) {
        let seq = pkt.header.sequence_number;
        let mut cursor = &mut self.head as *mut RtpPacketListItem;

        // SAFETY: We only ever dereference pointers to items owned by this list
        // within this function scope, and we do not hold aliased references.
        unsafe {
            while let Some(ref mut next_box) = (*cursor).next {
                let next_seq = next_box.packet.header.sequence_number;
                match compare_seq(seq, next_seq) {
                    0 => return, // duplicate
                    -1 => {
                        // Insert before `next_box`.
                        let taken = (*cursor).next.take();
                        (*cursor).next = Some(Box::new(RtpPacketListItem {
                            packet: pkt,
                            next: taken,
                        }));
                        self.size += 1;
                        return;
                    }
                    _ => {
                        // seq > next_seq, advance
                        cursor = &mut **next_box as *mut RtpPacketListItem;
                    }
                }
            }

            // Append at end.
            (*cursor).next = Some(Box::new(RtpPacketListItem {
                packet: pkt,
                next: None,
            }));
            self.size += 1;
        }
    }

    /// Pop and return the first packet. Panics if the list is empty.
    pub fn pop_first(&mut self) -> RtpPacket {
        let first = self.head.next.take().expect("pop_first on empty list");
        self.head.next = first.next;
        self.size -= 1;
        first.packet
    }

    /// Peek at the first packet without removing it. Panics if empty.
    pub fn peek_first(&self) -> &RtpPacket {
        &self
            .head
            .next
            .as_ref()
            .expect("peek_first on empty list")
            .packet
    }

    /// Returns true if the list is full (size >= max_size).
    pub fn full(&self) -> bool {
        self.size >= self.max_size
    }

    /// Returns true if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Number of packets in the list.
    pub fn len(&self) -> usize {
        self.size
    }

    /// Returns true if the first packet's seq is sequential with `done_seq`.
    pub fn is_first_sequential(&self) -> bool {
        let first = match self.head.next.as_ref() {
            Some(item) => item,
            None => return false,
        };
        if !self.done_seq_flag {
            return true;
        }
        sub_seq(first.packet.header.sequence_number, self.done_seq) == 1
    }

    /// Mark the given sequence number as the last fully-processed one.
    pub fn set_done_seq(&mut self, seq: u16) {
        self.done_seq_flag = true;
        self.done_seq = seq;
    }

    /// Reset the list to its initial state.
    pub fn reset(&mut self) {
        self.done_seq_flag = false;
        self.done_seq = 0;
        self.head.next = None;
        self.size = 0;
    }

    /// Iterate over packets in order without consuming them.
    pub fn iter(&self) -> RtpPacketListIter<'_> {
        RtpPacketListIter {
            current: self.head.next.as_deref(),
        }
    }

    /// Pop all packets that are sequential from the front of the list,
    /// starting with the packet whose seq equals `start_seq`.
    /// Returns the concatenated payloads and the last seq consumed.
    pub fn drain_sequential_from(&mut self, start_seq: u16) -> Option<(Bytes, u16)> {
        if self.is_empty() {
            return None;
        }

        // Verify the first packet matches the expected start.
        let first_seq = self.peek_first().header.sequence_number;
        if first_seq != start_seq {
            return None;
        }

        let mut buf = BytesMut::new();
        // Pop the first packet unconditionally.
        let pkt = self.pop_first();
        let mut last_seq = pkt.header.sequence_number;
        buf.extend_from_slice(&pkt.payload);

        // Continue popping while packets are sequential.
        loop {
            if self.is_empty() {
                break;
            }
            let next_seq = self.peek_first().header.sequence_number;
            if sub_seq(next_seq, last_seq) != 1 {
                break;
            }
            let pkt = self.pop_first();
            last_seq = pkt.header.sequence_number;
            buf.extend_from_slice(&pkt.payload);
        }

        Some((buf.freeze(), last_seq))
    }
}

/// Iterator over packets in a `RtpPacketList`.
pub struct RtpPacketListIter<'a> {
    current: Option<&'a RtpPacketListItem>,
}

impl<'a> Iterator for RtpPacketListIter<'a> {
    type Item = &'a RtpPacket;

    fn next(&mut self) -> Option<Self::Item> {
        self.current.map(|item| {
            self.current = item.next.as_deref();
            &item.packet
        })
    }
}

// SimpleRtpUnpacker -- a basic unpacker that reassembles by marker bit

/// A simple RTP unpacker that buffers packets in sequence order and emits
/// a concatenated payload whenever the marker bit is set (indicating the
/// last packet of a frame/access-unit).
///
/// This is suitable for codecs where the marker bit reliably signals frame
/// boundaries (e.g., many video codecs using FU-A fragmentation). For
/// codecs with more complex packetization (AAC with AU headers, etc.),
/// a specialized unpacker should be used.
pub struct SimpleRtpUnpacker {
    list: RtpPacketList,
}

impl SimpleRtpUnpacker {
    /// Create a new simple unpacker with the given reorder buffer size.
    pub fn new(max_buffer_size: usize) -> Self {
        SimpleRtpUnpacker {
            list: RtpPacketList::new(max_buffer_size),
        }
    }

    /// Try to unpack one complete frame from the front of the buffer.
    ///
    /// A frame is complete when we find a contiguous run of packets from
    /// the list head ending with a packet that has the marker bit set.
    fn try_unpack_one(&mut self) -> Option<Bytes> {
        if self.list.is_empty() {
            return None;
        }

        // Check if we have a contiguous run ending with a marker.
        let mut last_seq = None;
        let mut end_found = false;

        for pkt in self.list.iter() {
            let seq = pkt.header.sequence_number;
            match last_seq {
                None => {}
                Some(prev) => {
                    if sub_seq(seq, prev) != 1 {
                        // Gap in sequence -- cannot assemble.
                        return None;
                    }
                }
            }
            last_seq = Some(seq);
            if pkt.header.marker {
                end_found = true;
                break;
            }
        }

        if !end_found {
            return None;
        }

        // Drain and concatenate.
        let target_seq = last_seq.unwrap();
        let mut buf = BytesMut::new();
        loop {
            if self.list.is_empty() {
                break;
            }
            let pkt = self.list.pop_first();
            let seq = pkt.header.sequence_number;
            buf.extend_from_slice(&pkt.payload);
            if seq == target_seq {
                self.list.set_done_seq(seq);
                break;
            }
        }

        Some(buf.freeze())
    }
}

impl RtpUnpacker for SimpleRtpUnpacker {
    fn feed(&mut self, pkt: RtpPacket) -> Option<Bytes> {
        // Drop stale packets.
        if self.list.is_stale(pkt.header.sequence_number) {
            return None;
        }

        self.list.insert(pkt);

        // Try to assemble frames while possible.
        // The first successful assembly is returned; additional ones
        // are currently discarded (a callback-based approach would
        // handle multiple frames per feed).
        let mut result = None;

        // Try sequential unpack first.
        if self.list.is_first_sequential() {
            if let Some(payload) = self.try_unpack_one() {
                result = Some(payload);
            }
        }

        // If the buffer is full and we haven't assembled anything, force
        // an attempt (possibly with a gap), or discard the oldest packet.
        if result.is_none() && self.list.full() {
            if let Some(payload) = self.try_unpack_one() {
                result = Some(payload);
            } else {
                // Discard oldest.
                self.list.pop_first();
            }
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rtp::make_default_rtp_header;

    fn make_pkt(seq: u16, marker: bool, payload: &[u8]) -> RtpPacket {
        let mut hdr = make_default_rtp_header();
        hdr.sequence_number = seq;
        hdr.marker = marker;
        hdr.payload_type = 96;
        RtpPacket {
            header: hdr,
            payload: Bytes::copy_from_slice(payload),
        }
    }

    #[test]
    fn test_packet_list_insert_order() {
        let mut list = RtpPacketList::new(10);
        list.insert(make_pkt(3, false, b"c"));
        list.insert(make_pkt(1, false, b"a"));
        list.insert(make_pkt(2, false, b"b"));

        let p1 = list.pop_first();
        assert_eq!(p1.header.sequence_number, 1);
        let p2 = list.pop_first();
        assert_eq!(p2.header.sequence_number, 2);
        let p3 = list.pop_first();
        assert_eq!(p3.header.sequence_number, 3);
        assert!(list.is_empty());
    }

    #[test]
    fn test_packet_list_dedup() {
        let mut list = RtpPacketList::new(10);
        list.insert(make_pkt(1, false, b"a"));
        list.insert(make_pkt(1, false, b"a")); // duplicate
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_packet_list_stale() {
        let mut list = RtpPacketList::new(10);
        assert!(!list.is_stale(0)); // no done_seq yet
        list.set_done_seq(5);
        assert!(list.is_stale(5));
        assert!(list.is_stale(4));
        assert!(!list.is_stale(6));
    }

    #[test]
    fn test_packet_list_sequential() {
        let mut list = RtpPacketList::new(10);
        list.insert(make_pkt(1, false, b"a"));
        assert!(list.is_first_sequential()); // no done_seq flag yet

        list.set_done_seq(0);
        assert!(list.is_first_sequential()); // seq 1 follows done_seq 0

        list.set_done_seq(5);
        assert!(!list.is_first_sequential()); // seq 1 does not follow 5
    }

    #[test]
    fn test_simple_unpacker_single_packet_frame() {
        let mut unpacker = SimpleRtpUnpacker::new(64);
        let result = unpacker.feed(make_pkt(0, true, b"frame1"));
        assert_eq!(result.as_deref(), Some(b"frame1".as_slice()));
    }

    #[test]
    fn test_simple_unpacker_multi_packet_frame() {
        let mut unpacker = SimpleRtpUnpacker::new(64);
        // First fragment: no marker
        let r1 = unpacker.feed(make_pkt(0, false, b"part1"));
        assert!(r1.is_none());
        // Second fragment: marker set
        let r2 = unpacker.feed(make_pkt(1, true, b"part2"));
        assert_eq!(r2.as_deref(), Some(b"part1part2".as_slice()));
    }

    #[test]
    fn test_simple_unpacker_out_of_order() {
        let mut unpacker = SimpleRtpUnpacker::new(64);
        // First complete a frame (seq 0 with marker) to establish done_seq.
        let _ = unpacker.feed(make_pkt(0, true, b"frame0"));
        // Now arrive out of order: seq 2 first, then seq 1.
        let r1 = unpacker.feed(make_pkt(2, true, b"part2"));
        assert!(r1.is_none()); // can't assemble yet, seq 1 is missing
        let r2 = unpacker.feed(make_pkt(1, false, b"part1"));
        // Now both are present and sequential with marker at seq 2.
        assert_eq!(r2.as_deref(), Some(b"part1part2".as_slice()));
    }

    #[test]
    fn test_simple_unpacker_stale_dropped() {
        let mut unpacker = SimpleRtpUnpacker::new(64);
        // Complete a frame.
        let _ = unpacker.feed(make_pkt(0, true, b"frame0"));
        // Feed a stale packet (seq 0 already done).
        let r = unpacker.feed(make_pkt(0, false, b"stale"));
        assert!(r.is_none());
    }

    #[test]
    fn test_simple_unpacker_wrap_around() {
        let mut unpacker = SimpleRtpUnpacker::new(64);
        let r1 = unpacker.feed(make_pkt(65535, false, b"a"));
        assert!(r1.is_none());
        let r2 = unpacker.feed(make_pkt(0, true, b"b"));
        assert_eq!(r2.as_deref(), Some(b"ab".as_slice()));
    }
}
