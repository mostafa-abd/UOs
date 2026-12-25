//! The surfaces on one display: the wallpaper, and on it the clock and the form. The compositor
//! shows nothing else there while the screen is locked.

use crate::{board, crowd, look};
use crate::paint::Canvas;
use crate::wayland::Arg::{New, Number};
use crate::wayland::Wayland;
use crate::words::Words;
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd};

/// The space below the keyboard and its button.
const FOOT: i32 = 16;
/// Formats of wl_shm: with and without the part that says how much is seen through.
const CLEAR: u32 = 0;
const SOLID: u32 = 1;

/// What the compositor offers, by the numbers of the objects.
#[derive(Default)]
pub struct Offers {
    pub compositor: u32,
    pub subcompositor: u32,
    pub shm: u32,
    pub viewporter: u32,
    /// Only for sizes of text between 100 and 200 percent. It may be missing.
    pub scales: u32,
    pub locker: u32,
    /// Only for the arrow of the pointer. It may be missing.
    pub shapes: u32,
    pub seat: u32,
    /// Only for the keyboard on the desktop.
    pub layers: u32,
    pub keyboards: u32,
}

impl Offers {
    pub fn is_enough(&self) -> bool {
        [self.compositor, self.subcompositor, self.shm, self.viewporter, self.locker, self.seat].iter().all(|object| *object != 0)
    }
}

/// Memory that the compositor reads too.
pub struct Buffer {
    pub id: u32,
    width: usize,
    height: usize,
    memory: *mut u32,
    busy: bool,
}

impl Buffer {
    fn new(wayland: &Wayland, shm: u32, width: usize, height: usize, format: u32) -> std::io::Result<Self> {
        let (row, size) = (width * 4, width * 4 * height);
        let (file, memory) = unsafe {
            let id = libc::memfd_create(c"lock".as_ptr(), libc::MFD_CLOEXEC);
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
        let pool = wayland.send_file(shm, 0, &[New, Number(size as u32)], &file);
        let args = [New, Number(0), Number(width as u32), Number(height as u32), Number(row as u32), Number(format)];
        let id = wayland.send(pool, 0, &args);
        wayland.send(pool, 1, &[]);
        Ok(Buffer { id, width, height, memory: memory.cast(), busy: false })
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.memory, self.width * self.height) }
    }

    /// The wallpaper, which never changes and is the same on every display.
    pub fn picture(wayland: &Wayland, shm: u32, (width, height, dots): &(usize, usize, Vec<u32>)) -> std::io::Result<Self> {
        let mut buffer = Buffer::new(wayland, shm, *width, *height, SOLID)?;
        buffer.pixels().copy_from_slice(dots);
        Ok(buffer)
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.memory.cast(), self.width * self.height * 4) };
    }
}

/// The clock, the row of people, the form or the keyboard.
pub struct Part {
    pub surface: u32,
    place: u32,
    view: u32,
    pub size: [i32; 2],
    buffers: Vec<Buffer>,
    /// What it shows is old.
    pub stale: bool,
}

impl Part {
    fn new(wayland: &Wayland, offers: &Offers, parent: u32, size: [i32; 2]) -> Self {
        let surface = wayland.send(offers.compositor, 0, &[New]);
        let place = wayland.send(offers.subcompositor, 1, &[New, Number(surface), Number(parent)]);
        // It changes without the wallpaper behind it.
        wayland.send(place, 5, &[]);
        Part::on(wayland, offers, surface, place, size)
    }

    /// `place` is 0 for a surface that is not a part of another one.
    pub fn on(wayland: &Wayland, offers: &Offers, surface: u32, place: u32, size: [i32; 2]) -> Self {
        let view = wayland.send(offers.viewporter, 1, &[New, Number(surface)]);
        Part { surface, place, view, size, buffers: Vec::new(), stale: true }
    }

    /// Nothing of it is seen until it is drawn again.
    pub fn hide(&mut self, wayland: &Wayland) {
        wayland.send(self.surface, 1, &[0, 0, 0].map(Number));
        wayland.send(self.surface, 6, &[]);
        self.stale = false;
    }

    /// Draws into memory that the compositor does not read just now. If there is none, the part
    /// stays stale until some is free.
    pub fn draw(&mut self, wayland: &Wayland, shm: u32, scale: f32, paint: impl FnOnce(&mut Canvas)) {
        let [width, height] = self.size.map(|side| (side as f32 * scale).round() as usize);
        let fits = |buffer: &Buffer| (buffer.width, buffer.height) == (width, height);
        let free = self.buffers.iter().position(|buffer| fits(buffer) && !buffer.busy);
        let at = match free {
            Some(at) => at,
            None if self.buffers.iter().filter(|buffer| fits(buffer)).count() > 1 => return,
            None => match Buffer::new(wayland, shm, width, height, CLEAR) {
                Ok(buffer) => {
                    self.buffers.push(buffer);
                    self.buffers.len() - 1
                }
                Err(error) => return eprintln!("There is no memory to draw: {error}"),
            },
        };
        let buffer = &mut self.buffers[at];
        buffer.busy = true;
        let id = buffer.id;
        let pixels = buffer.pixels();
        pixels.fill(0);
        paint(&mut Canvas { width, height, pixels });
        wayland.send(self.view, 2, &self.size.map(|side| Number(side as u32)));
        wayland.send(self.surface, 1, &[Number(id), Number(0), Number(0)]);
        wayland.send(self.surface, 9, &[0, 0, width as u32, height as u32].map(Number));
        wayland.send(self.surface, 6, &[]);
        self.stale = false;
        self.forget(wayland, |buffer| buffer.busy || fits(buffer));
    }

    fn forget(&mut self, wayland: &Wayland, keep: impl Fn(&Buffer) -> bool) {
        self.buffers.retain(|buffer| {
            let kept = keep(buffer);
            if !kept {
                wayland.send(buffer.id, 0, &[]);
            }
            kept
        });
    }

    /// The compositor has read this memory and does not need it any more.
    pub fn release(&mut self, buffer: u32) {
        self.buffers.iter_mut().filter(|other| other.id == buffer).for_each(|buffer| buffer.busy = false);
    }

    fn end(&mut self, wayland: &Wayland) {
        for object in [self.view, self.place, self.surface] {
            wayland.send(object, 0, &[]);
        }
        self.forget(wayland, |_| false);
    }
}

pub struct Screen {
    /// The number of the display in the list of the compositor.
    pub name: u32,
    surface: u32,
    pub cover: u32,
    view: u32,
    pub scaler: u32,
    /// The compositor tells through this when the first picture was shown.
    pub frame: u32,
    pub is_seen: bool,
    /// The size of text, in parts of 120.
    pub scale: u32,
    pub size: [i32; 2],
    pub clock: Part,
    /// Who can sign in. It stays empty for one person.
    pub people: Part,
    pub form: Part,
    /// The keyboard. It stays empty until somebody wants it.
    pub board: Part,
    /// Shows the keyboard and hides it.
    pub button: Part,
}

impl Screen {
    pub fn new(wayland: &Wayland, offers: &Offers, lock: u32, name: u32, output: u32) -> Self {
        let surface = wayland.send(offers.compositor, 0, &[New]);
        let view = wayland.send(offers.viewporter, 1, &[New, Number(surface)]);
        let scaler = if offers.scales == 0 { 0 } else { wayland.send(offers.scales, 1, &[New, Number(surface)]) };
        let clock = Part::new(wayland, offers, surface, look::CLOCK);
        let people = Part { stale: false, ..Part::new(wayland, offers, surface, crowd::ROW) };
        let form = Part::new(wayland, offers, surface, look::FORM);
        let board = Part { stale: false, ..Part::new(wayland, offers, surface, [1, 1]) };
        let button = Part::new(wayland, offers, surface, board::BUTTON);
        let cover = wayland.send(lock, 1, &[New, Number(surface), Number(output)]);
        Screen {
            name, surface, cover, view, scaler, frame: 0, is_seen: false, scale: 120, size: [0, 0], clock, people, form,
            board, button,
        }
    }

    /// The compositor says how large the display is, at the beginning and after each change.
    pub fn resize(&mut self, wayland: &Wayland, serial: u32, size: [i32; 2], picture: &Buffer, board: Option<[i32; 2]>) {
        wayland.send(self.cover, 1, &[Number(serial)]);
        let [width, height] = size;
        if width < 1 || height < 1 {
            return;
        }
        let part = look::cut([picture.width as f64, picture.height as f64], [width.into(), height.into()]);
        wayland.send(self.view, 1, &part.map(|side| Number((side * 256.0) as u32)));
        wayland.send(self.view, 2, &size.map(|side| Number(side as u32)));
        self.size = size;
        self.arrange(wayland, board);
        wayland.send(self.surface, 1, &[Number(picture.id), Number(0), Number(0)]);
        wayland.send(self.surface, 9, &[0, 0, picture.width as u32, picture.height as u32].map(Number));
        if self.frame == 0 {
            self.frame = wayland.send(self.surface, 3, &[New]);
        }
        wayland.send(self.surface, 6, &[]);
        (self.clock.stale, self.form.stale, self.button.stale) = (true, true, true);
    }

    /// Puts everything in its place. With a keyboard of this size, the others stand above it. It
    /// counts from the next picture of the wallpaper on, see `show`.
    pub fn arrange(&mut self, wayland: &Wayland, board: Option<[i32; 2]>) {
        let [width, height] = self.size;
        let (mut people, mut form) = (crowd::place(width, height), look::place_form(width, height));
        if let Some(size) = board {
            self.board.size = size;
            form[1] = form[1].min(height - size[1] - FOOT - look::FORM[1] + 20);
            people[1] = people[1].min(form[1] - crowd::ROW[1] + 8);
        }
        let [wide, high] = self.board.size;
        let button = [width - board::BUTTON[0] - FOOT, height - board::BUTTON[1] - FOOT];
        let places = [
            (&self.clock, look::place_clock(width, height)), (&self.people, people), (&self.form, form),
            (&self.board, [(width - wide) / 2, height - high - FOOT]), (&self.button, button),
        ];
        for (part, [x, y]) in places {
            wayland.send(part.place, 1, &[Number(x as u32), Number(y as u32)]);
        }
    }

    pub fn show(&self, wayland: &Wayland) {
        wayland.send(self.surface, 6, &[]);
    }

    pub fn factor(&self) -> f32 {
        self.scale as f32 / 120.0
    }

    fn parts(&mut self) -> [&mut Part; 5] {
        [&mut self.clock, &mut self.people, &mut self.form, &mut self.board, &mut self.button]
    }

    pub fn release(&mut self, buffer: u32) {
        self.parts().into_iter().for_each(|part| part.release(buffer));
    }

    /// The display is gone.
    pub fn end(mut self, wayland: &Wayland) {
        self.parts().into_iter().for_each(|part| part.end(wayland));
        if self.scaler != 0 {
            wayland.send(self.scaler, 0, &[]);
        }
        for object in [self.cover, self.view, self.surface] {
            wayland.send(object, 0, &[]);
        }
    }
}

/// Waits until one of these has news. Files with the number -1 are left out.
pub fn wait<const N: usize>(files: [i32; N], timeout: i32) -> [bool; N] {
    let mut waiting = files.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    unsafe { libc::poll(waiting.as_mut_ptr(), N as _, timeout) };
    waiting.map(|file| file.revents != 0)
}

/// Rings at the start of each minute, also right after the computer slept or the clock was set.
pub struct Minutes(File);

impl Minutes {
    pub fn new() -> std::io::Result<Self> {
        let id = unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) };
        if id < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let minutes = Minutes(unsafe { File::from_raw_fd(id) });
        minutes.wind();
        Ok(minutes)
    }

    pub fn number(&self) -> i32 {
        self.0.as_raw_fd()
    }

    pub fn wind(&self) {
        let _ = std::io::Read::read(&mut &self.0, &mut [0; 8]);
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut next: libc::itimerspec = std::mem::zeroed();
            next.it_value.tv_sec = now - now % 60 + 60;
            let how = libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET;
            libc::timerfd_settime(self.0.as_raw_fd(), how, &next, std::ptr::null_mut());
        }
    }
}

/// The time and the day here, such as "9:41" and "Wed Dec 23".
pub fn now(words: &Words) -> (String, String) {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        // Reads the time zone again each time, and only this thread uses it.
        let Some(time) = libc::localtime(&now).as_ref() else { return Default::default() };
        let (weekday, month) = (time.tm_wday as usize % 7, time.tm_mon as usize % 12);
        let day = words.date(weekday, time.tm_mday, month);
        let day = day.unwrap_or_else(|| format!("{} {} {}", DAYS[weekday], MONTHS[month], time.tm_mday));
        let minute = time.tm_min;
        if words.has_24_hours() {
            return (format!("{:02}:{minute:02}", time.tm_hour), day);
        }
        (format!("{}:{minute:02}", (time.tm_hour + 11) % 12 + 1), day)
    }
}
