//! The connection to the compositor, the displays, and memory that the compositor reads too.

use crate::paint::Canvas;
use crate::wayland::Arg::{New, Number, Text};
use crate::wayland::Wayland;
use std::fs::File;
use std::os::fd::FromRawFd;

/// Formats of wl_shm: with and without the part that says how much is seen through.
pub const CLEAR: u32 = 0;
pub const SOLID: u32 = 1;

/// What the compositor offers, by the numbers of the objects.
#[derive(Default)]
pub struct Offers {
    pub compositor: u32,
    pub subcompositor: u32,
    pub shm: u32,
    pub viewporter: u32,
    pub layers: u32,
    pub seat: u32,
    pub places: u32,
    pub copier: u32,
    pub shapes: u32,
    pub hands: u32,
    pub windows: u32,
    pub shells: u32,
    pub data: u32,
}

impl Offers {
    pub fn is_enough(&self) -> bool {
        [self.compositor, self.subcompositor, self.shm, self.viewporter, self.layers, self.seat].iter().all(|object| *object != 0)
    }
}

/// A display. Places and sizes are in points, as windows see them.
#[derive(Default)]
pub struct Output {
    pub global: u32,
    pub id: u32,
    pub place_id: u32,
    pub name: String,
    pub mode: [i32; 2],
    pub turn: u32,
    pub place: [i32; 2],
    pub size: [i32; 2],
}

impl Output {
    /// How many dots of the display one point has.
    pub fn scale(&self) -> f32 {
        let wide = self.mode[(self.turn % 2) as usize];
        if self.size[0] > 0 && wide > 0 { wide as f32 / self.size[0] as f32 } else { 1.0 }
    }
}

pub struct Link {
    pub wayland: Wayland,
    pub offers: Offers,
    pub outputs: Vec<Output>,
}

impl Link {
    pub fn send(&self, object: u32, opcode: u16, args: &[u32]) {
        let args: Vec<_> = args.iter().map(|value| Number(*value)).collect();
        self.wayland.send(object, opcode, &args);
    }

    /// A new object that needs nothing but its number.
    pub fn make(&self, object: u32, opcode: u16) -> u32 {
        self.wayland.send(object, opcode, &[New])
    }

    /// The display with this name, or else the first.
    pub fn output(&self, name: &str) -> Option<&Output> {
        self.outputs.iter().find(|output| output.name == name).or(self.outputs.first())
    }

    /// The display under a point of the desktop.
    pub fn output_at(&self, x: i32, y: i32) -> Option<&Output> {
        self.outputs.iter().find(|output| {
            let [left, top] = output.place;
            (left..left + output.size[0]).contains(&x) && (top..top + output.size[1]).contains(&y)
        })
    }
}

pub struct Buffer {
    pub id: u32,
    pub width: usize,
    pub height: usize,
    memory: *mut u32,
    pub busy: bool,
}

impl Buffer {
    pub fn new(link: &Link, width: usize, height: usize, format: u32) -> std::io::Result<Self> {
        let (row, size) = (width * 4, width * 4 * height);
        let (file, memory) = unsafe {
            let id = libc::memfd_create(c"overlay".as_ptr(), libc::MFD_CLOEXEC);
            if id < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let file = File::from_raw_fd(id);
            file.set_len(size as u64)?;
            let access = libc::PROT_READ | libc::PROT_WRITE;
            (file, libc::mmap(std::ptr::null_mut(), size, access, libc::MAP_SHARED, id, 0))
        };
        if memory == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        let pool = link.wayland.send_file(link.offers.shm, 0, &[New, Number(size as u32)], &file);
        let args = [New, Number(0), Number(width as u32), Number(height as u32), Number(row as u32), Number(format)];
        let id = link.wayland.send(pool, 0, &args);
        link.send(pool, 1, &[]);
        Ok(Buffer { id, width, height, memory: memory.cast(), busy: false })
    }

    /// A small one of one colour. A surface stretches it to any size.
    pub fn plain(link: &Link, color: u32) -> std::io::Result<Self> {
        let mut buffer = Buffer::new(link, 8, 8, if color >> 24 == 0xff { SOLID } else { CLEAR })?;
        buffer.pixels().fill(color);
        Ok(buffer)
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.memory, self.width * self.height) }
    }

    pub fn end(self, link: &Link) {
        link.send(self.id, 0, &[]);
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.memory.cast(), self.width * self.height * 4) };
    }
}

/// The memories of one surface that changes. One is drawn while the compositor reads another.
#[derive(Default)]
pub struct Papers(Vec<Buffer>);

impl Papers {
    /// Draws into memory that is free just now and returns its number, or nothing when all is read.
    pub fn paint(&mut self, link: &Link, width: usize, height: usize, draw: impl FnOnce(&mut Canvas)) -> Option<u32> {
        let fits = |buffer: &Buffer| (buffer.width, buffer.height) == (width, height);
        let at = match self.0.iter().position(|buffer| fits(buffer) && !buffer.busy) {
            Some(at) => at,
            None if self.0.iter().filter(|buffer| fits(buffer)).count() > 2 => return None,
            None => match Buffer::new(link, width, height, CLEAR) {
                Ok(buffer) => {
                    self.0.push(buffer);
                    self.0.len() - 1
                }
                Err(error) => {
                    eprintln!("There is no memory to draw: {error}");
                    return None;
                }
            },
        };
        let buffer = &mut self.0[at];
        buffer.busy = true;
        let id = buffer.id;
        let pixels = buffer.pixels();
        pixels.fill(0);
        draw(&mut Canvas { width, height, pixels });
        self.forget(link, |buffer| buffer.busy || fits(buffer));
        Some(id)
    }

    fn forget(&mut self, link: &Link, keep: impl Fn(&Buffer) -> bool) {
        self.0.retain(|buffer| {
            let kept = keep(buffer);
            if !kept {
                link.send(buffer.id, 0, &[]);
            }
            kept
        });
    }

    pub fn release(&mut self, id: u32) {
        self.0.iter_mut().filter(|buffer| buffer.id == id).for_each(|buffer| buffer.busy = false);
    }

    pub fn end(&mut self, link: &Link) {
        self.forget(link, |_| false);
    }
}

/// A surface above all windows, at a fixed place of one display.
pub struct Sheet {
    pub surface: u32,
    pub layer: u32,
    pub view: u32,
    /// The global number of its display.
    pub output: u32,
    /// Its place on that display, and its size.
    pub place: [i32; 2],
    pub size: [i32; 2],
    pub scale: f32,
    pub is_ready: bool,
    /// The compositor tells through this when it is time for the next picture.
    pub frame: u32,
}

impl Sheet {
    /// With `keys` it gets all keys as long as it is there.
    pub fn new(link: &Link, output: &Output, [x, y, width, height]: [i32; 4], keys: bool) -> Self {
        let surface = link.make(link.offers.compositor, 0);
        let view = link.wayland.send(link.offers.viewporter, 1, &[New, Number(surface)]);
        const OVERLAY: u32 = 3;
        let args = [New, Number(surface), Number(output.id), Number(OVERLAY), Text("universal-os")];
        let layer = link.wayland.send(link.offers.layers, 0, &args);
        link.send(layer, 0, &[width as u32, height as u32]);
        // Top and left. It may also lie over the menu bar and the dock.
        link.send(layer, 1, &[1 | 4]);
        link.send(layer, 2, &[-1i32 as u32]);
        link.send(layer, 3, &[y as u32, 0, 0, x as u32]);
        link.send(layer, 4, &[keys.into()]);
        link.send(surface, 6, &[]);
        let place = [x, y];
        Sheet {
            surface, layer, view, output: output.global, place, size: [width, height], scale: output.scale(), is_ready: false,
            frame: 0,
        }
    }

    pub fn configured(&mut self, link: &Link, serial: u32) {
        link.send(self.layer, 6, &[serial]);
        self.is_ready = true;
    }

    pub fn dots(&self) -> [usize; 2] {
        self.size.map(|side| (side as f32 * self.scale).round().max(1.0) as usize)
    }

    /// Shows this memory and asks to hear when it was shown.
    pub fn show(&mut self, link: &Link, buffer: u32) {
        link.send(self.view, 2, &self.size.map(|side| side as u32));
        link.send(self.surface, 1, &[buffer, 0, 0]);
        link.send(self.surface, 9, &[0, 0, i32::MAX as u32, i32::MAX as u32]);
        if self.frame == 0 {
            self.frame = link.make(self.surface, 3);
        }
        link.send(self.surface, 6, &[]);
    }

    /// Only these parts of it can be clicked. What lies under the rest gets the clicks there.
    pub fn catch(&self, link: &Link, parts: &[[i32; 4]]) {
        let region = link.make(link.offers.compositor, 1);
        for part in parts {
            link.send(region, 1, &part.map(|side| side as u32));
        }
        link.send(self.surface, 5, &[region]);
        link.send(region, 0, &[]);
    }

    pub fn end(&self, link: &Link) {
        link.send(self.layer, 7, &[]);
        link.send(self.view, 0, &[]);
        link.send(self.surface, 0, &[]);
    }
}
