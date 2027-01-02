//! Byte-by-byte UARTSwitchCon 1.2 session state machine with reset-free resync.

use crate::wire::{
    verify_packet, ControllerInput, CMD_CHOCO_1, CMD_CHOCO_2, CMD_SYNC_1, CMD_SYNC_2,
    CMD_SYNC_START, RESP_CHOCO_1, RESP_CHOCO_OK, RESP_SYNC_1, RESP_SYNC_OK, RESP_SYNC_START,
    RESP_UPDATE_NACK,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    OutOfSync,
    SyncStart,
    Sync1,
    ChocoSync1,
    SyncedVanilla,
    SyncedChocolate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UartStep {
    None,
    Reply(u8),
    Input(ControllerInput),
    Resynced { reply: u8 },
}

pub struct UartSession {
    state: SyncState,
    buf: [u8; 9],
    buf_len: usize,
}

impl Default for UartSession {
    fn default() -> Self {
        Self::new()
    }
}

impl UartSession {
    pub const fn new() -> Self {
        Self {
            state: SyncState::OutOfSync,
            buf: [0u8; 9],
            buf_len: 0,
        }
    }

    pub const fn state(&self) -> SyncState {
        self.state
    }

    pub const fn is_synced(&self) -> bool {
        matches!(
            self.state,
            SyncState::SyncedVanilla | SyncState::SyncedChocolate
        )
    }

    pub const fn has_partial_frame(&self) -> bool {
        self.buf_len > 0
    }

    fn finish_frame(&mut self, byte: u8, decode: fn(&[u8; 8]) -> ControllerInput) -> UartStep {
        self.buf[self.buf_len] = byte;
        self.buf_len += 1;
        if self.buf_len < 9 {
            return UartStep::None;
        }

        let [b0, b1, b2, b3, b4, b5, b6, b7, crc] = self.buf;
        let payload = [b0, b1, b2, b3, b4, b5, b6, b7];
        self.buf_len = 0;

        if verify_packet(&self.buf) {
            UartStep::Input(decode(&payload))
        } else if crc == CMD_SYNC_START {
            self.state = SyncState::SyncStart;
            UartStep::Resynced {
                reply: RESP_SYNC_START,
            }
        } else {
            UartStep::Reply(RESP_UPDATE_NACK)
        }
    }

    /// Feed a single incoming byte from UART0 or USB Serial/JTAG.
    pub fn feed_byte(&mut self, byte: u8) -> UartStep {
        match self.state {
            SyncState::SyncedChocolate => {
                self.finish_frame(byte, ControllerInput::from_chocolate_frame)
            }
            SyncState::SyncedVanilla => {
                self.finish_frame(byte, ControllerInput::from_vanilla_frame)
            }
            SyncState::OutOfSync => {
                if byte == CMD_SYNC_START {
                    self.state = SyncState::SyncStart;
                    self.buf_len = 0;
                    UartStep::Reply(RESP_SYNC_START)
                } else {
                    UartStep::None
                }
            }
            SyncState::SyncStart => {
                if byte == CMD_SYNC_START {
                    UartStep::Reply(RESP_SYNC_START)
                } else if byte == CMD_CHOCO_1 {
                    self.state = SyncState::ChocoSync1;
                    UartStep::Reply(RESP_CHOCO_1)
                } else if byte == CMD_SYNC_1 {
                    self.state = SyncState::Sync1;
                    UartStep::Reply(RESP_SYNC_1)
                } else {
                    self.state = SyncState::OutOfSync;
                    UartStep::None
                }
            }
            SyncState::ChocoSync1 => {
                if byte == CMD_CHOCO_2 {
                    self.state = SyncState::SyncedChocolate;
                    self.buf_len = 0;
                    UartStep::Reply(RESP_CHOCO_OK)
                } else if byte == CMD_SYNC_START {
                    self.state = SyncState::SyncStart;
                    UartStep::Reply(RESP_SYNC_START)
                } else {
                    self.state = SyncState::OutOfSync;
                    UartStep::None
                }
            }
            SyncState::Sync1 => {
                if byte == CMD_SYNC_2 {
                    self.state = SyncState::SyncedVanilla;
                    self.buf_len = 0;
                    UartStep::Reply(RESP_SYNC_OK)
                } else if byte == CMD_SYNC_START {
                    self.state = SyncState::SyncStart;
                    UartStep::Reply(RESP_SYNC_START)
                } else {
                    self.state = SyncState::OutOfSync;
                    UartStep::None
                }
            }
        }
    }

    /// Call after an RX idle gap (> ~40 ms) while bytes remain buffered.
    /// Converts lone `0xFF` bursts into a clean reset-free resync and drops truncated noise.
    pub fn on_rx_idle_gap(&mut self) -> UartStep {
        if self.buf_len == 0 {
            return UartStep::None;
        }
        let all_ff = self.buf[..self.buf_len]
            .iter()
            .all(|&b| b == CMD_SYNC_START);
        self.buf_len = 0;
        if self.is_synced() && all_ff {
            self.state = SyncState::SyncStart;
            UartStep::Resynced {
                reply: RESP_SYNC_START,
            }
        } else {
            UartStep::None
        }
    }
}
