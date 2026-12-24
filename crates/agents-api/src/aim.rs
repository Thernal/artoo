//! Where a comment for an agent goes (the owner, 2026-12-24: several chats at once). The rule that finds it is the
//! agents'; what it says is here.

use crate::bus::Chat;
use crate::comment::Sent;

/// Where a comment goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    Chat(Box<Chat>),
    /// To a chat that ended, by its session and title: another is to be picked.
    Gone(Sent),
    /// To none yet: one is to be picked.
    Ask,
}

impl Aim {
    pub fn chat(&self) -> Option<&Chat> {
        match self {
            Aim::Chat(chat) => Some(chat),
            _ => None,
        }
    }

    /// What a draft written for it keeps: its chat; the one that ended, so sending it asks; nothing.
    pub fn bound(&self) -> Option<Sent> {
        match self {
            Aim::Chat(chat) => Some(bind(chat)),
            Aim::Gone(gone) => Some(gone.clone()),
            Aim::Ask => None,
        }
    }
}

/// `chat` as what a draft keeps until it is sent: no batch, never handed over.
pub fn bind(chat: &Chat) -> Sent {
    Sent {
        session: chat.session.clone(),
        title: chat.title.clone(),
        ..Default::default()
    }
}
