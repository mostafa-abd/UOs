//! "Forgot PIN?" on the locked screen: first the password, then a new PIN twice. The password waits
//! here until the end, because only the keeper sets the PIN, together with opening the screen.

use crate::pin_rule::problem;
use crate::secret::Secret;
use std::time::{Duration, Instant};

/// The password does not wait for somebody who has left.
const LONGEST: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    /// Nobody has forgotten anything.
    #[default]
    None,
    Password,
    New,
    Again,
}

#[derive(Default)]
pub struct Forgot {
    pub step: Step,
    pub password: Secret,
    pub pin: Secret,
    pub until: Option<Instant>,
}

impl Forgot {
    pub fn begin(&mut self) {
        *self = Forgot { step: Step::Password, ..Default::default() };
    }

    pub fn end(&mut self) {
        *self = Forgot::default();
    }

    /// The keeper said that this password is right.
    pub fn password_is_right(&mut self) {
        (self.step, self.until) = (Step::New, Some(Instant::now() + LONGEST));
    }

    pub fn is_over(&self) -> bool {
        self.until.is_some_and(|until| until <= Instant::now())
    }

    /// Takes a PIN that was typed. True when it was typed twice, and otherwise there is something to say.
    pub fn typed(&mut self, typed: &mut Secret) -> Result<bool, String> {
        self.until = Some(Instant::now() + LONGEST);
        if self.step == Step::New {
            if let Some(problem) = problem(typed.text()) {
                typed.clear();
                return Err(problem);
            }
            self.pin = typed.take();
            self.step = Step::Again;
            return Ok(false);
        }
        let again = typed.take();
        if again.text() == self.pin.text() {
            return Ok(true);
        }
        self.pin.clear();
        self.step = Step::New;
        Err("The two PINs do not match. Try again".into())
    }

    /// What stands in the empty field.
    pub fn placeholder(&self) -> &'static str {
        match self.step {
            Step::None | Step::Password => "Enter Password",
            Step::New => "New PIN",
            Step::Again => "New PIN again",
        }
    }

    /// What to do is said until there is something else to say.
    pub fn help(&self) -> &'static str {
        match self.step {
            Step::None | Step::Again => "",
            Step::Password => "With your password, you can choose a new PIN",
            Step::New => "Choose a new PIN with 4 to 12 digits",
        }
    }

    /// The words below the field that can be pressed.
    pub fn link(&self, has_pin: bool) -> &'static str {
        match self.step {
            Step::None if has_pin => "Forgot PIN?",
            Step::None => "",
            Step::Password => "Back",
            Step::New | Step::Again => "Later",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Sign;

    fn secret(text: &str) -> Secret {
        let mut secret = Secret::new();
        text.bytes().for_each(|letter| secret.press(Sign::Letter(letter)));
        secret
    }

    #[test]
    fn a_new_pin_is_typed_twice() {
        let mut forgot = Forgot::default();
        assert_eq!((forgot.link(true), forgot.link(false), forgot.is_over()), ("Forgot PIN?", "", false));
        forgot.begin();
        assert_eq!((forgot.step, forgot.link(true)), (Step::Password, "Back"));
        forgot.password = secret("correct horse");
        forgot.password_is_right();
        for wrong in ["", "123", "1234", "word", "1111"] {
            assert!(forgot.typed(&mut secret(wrong)).is_err(), "{wrong}");
            assert_eq!(forgot.step, Step::New);
        }
        let mut typed = secret("2580");
        assert_eq!(forgot.typed(&mut typed), Ok(false));
        assert_eq!((typed.len(), forgot.step), (0, Step::Again));
        assert!(forgot.typed(&mut secret("2581")).is_err() && forgot.step == Step::New && forgot.pin.len() == 0);
        assert_eq!(forgot.typed(&mut secret("2580")), Ok(false));
        assert_eq!(forgot.typed(&mut secret("2580")), Ok(true));
        assert_eq!((forgot.password.text(), forgot.pin.text()), ("correct horse", "2580"));
        forgot.until = Some(Instant::now());
        assert!(forgot.is_over());
        forgot.end();
        assert!(forgot.password.len() + forgot.pin.len() == 0 && !forgot.is_over());
    }
}
