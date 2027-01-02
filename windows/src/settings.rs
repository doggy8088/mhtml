//! What the reader remembers: the theme, shared with the `mhtml` command through
//! the config file, the size and color of its windows, and the zoom.

use std::ffi::c_void;

use clap::Parser;
use mhtml::cli::Cli;
use mhtml::config_cmd::{self, Key};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

use crate::window::Kind;

const READER: PCWSTR = w!(r"Software\mhtml\Reader");

pub fn set_theme(name: &str) -> anyhow::Result<()> {
    let cli = Cli::parse_from(["mhtml"]);
    config_cmd::run(&cli, Some(Key::Theme), &[name.to_string()], false)
}

fn key(kind: Kind) -> PCWSTR {
    match kind {
        Kind::Document => w!(r"Software\mhtml\Reader\Document"),
        Kind::Preview => w!(r"Software\mhtml\Reader\Preview"),
    }
}

/// Width and height at 100% scale.
pub fn size(kind: Kind) -> Option<(u32, u32)> {
    Some((
        read(key(kind), w!("Width"))?,
        read(key(kind), w!("Height"))?,
    ))
}

pub fn set_size(kind: Kind, (width, height): (u32, u32)) {
    write(key(kind), w!("Width"), width);
    write(key(kind), w!("Height"), height);
}

/// In percent.
pub fn zoom() -> Option<u32> {
    read(READER, w!("Zoom")).filter(|percent| (25..=500).contains(percent))
}

pub fn set_zoom(percent: u32) {
    write(READER, w!("Zoom"), percent);
}

/// Background of the last page, as red, green and blue.
pub fn color() -> [u8; 3] {
    let [r, g, b, _] = read(READER, w!("Color")).unwrap_or(0xFF_FFFF).to_le_bytes();
    [r, g, b]
}

pub fn set_color([r, g, b]: [u8; 3]) {
    write(READER, w!("Color"), u32::from_le_bytes([r, g, b, 0]));
}

fn read(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0_u32;
    let mut len = size_of::<u32>() as u32;
    // SAFETY: the buffer is a u32 and its size is passed along.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast::<c_void>()),
            Some(&mut len),
        )
    };
    result.is_ok().then_some(value)
}

fn write(key: PCWSTR, name: PCWSTR, value: u32) {
    // SAFETY: the value is a u32 and its size is passed along.
    let _ = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_DWORD.0,
            Some((&raw const value).cast()),
            size_of::<u32>() as u32,
        )
    };
}
