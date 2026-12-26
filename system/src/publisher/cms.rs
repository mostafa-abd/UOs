//! Signatures of Windows programs (Authenticode): a list with the sum of the file in it, the
//! certificates of who signed it, and mostly a note by somebody else about the time. A certificate is
//! good for a few years only, and with such a note the signature stays good after that.
//!
//! The format: RFC 5652, RFC 3161, and "Windows Authenticode Portable Executable Signature Format".

use super::cert::{is_trusted, Cert, Sum, MOST, SIGNS_CODE, SIGNS_TIME};
use super::der::{list, part, write, Reader, BYTES, LIST, NUMBER, OID, SET, SHORT_TIME, TIME};
use super::Maker;
use rustls::pki_types::CertificateDer;

const SIGNED: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 7, 2];
/// 1.3.6.1.4.1.311.2.1.4: the sum of a program.
const PROGRAM: &[u8] = &[0x2B, 6, 1, 4, 1, 0x82, 0x37, 2, 1, 4];
/// 1.2.840.113549.1.9.16.1.4: a note about the time.
const MOMENT: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 16, 1, 4];
const SUM_OF_CONTENT: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 4];
const KIND_OF_CONTENT: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 3];
const PSS: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 10];
/// 1.3.6.1.4.1.311.3.3.1 and 1.3.6.1.4.1.311.2.4.1
const TIME_NOTE: &[u8] = &[0x2B, 6, 1, 4, 1, 0x82, 0x37, 3, 3, 1];
/// 1.2.840.113549.1.9.6: the older kind of note, which is another signature on the signature.
const COUNTER: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 6];
const WHEN: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 5];
const DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 7, 1];
const SECOND: &[u8] = &[0x2B, 6, 1, 4, 1, 0x82, 0x37, 2, 4, 1];

pub struct Signature<'a> {
    kind: &'a [u8],
    content: &'a [u8],
    certs: Vec<&'a [u8]>,
    issuer: &'a [u8],
    serial: &'a [u8],
    sum: Option<Sum>,
    /// What was signed: some facts, and one of them is the sum of the content.
    facts: &'a [u8],
    is_pss: bool,
    made: &'a [u8],
    /// Notes that were put in later, and that nobody signed.
    notes: &'a [u8],
}

/// The values of one of the facts.
fn value<'a>(facts: &'a [u8], name: &[u8]) -> impl Iterator<Item = &'a [u8]> {
    let mine = move |bytes: &[u8]| bytes == name;
    let mut found = Vec::new();
    for fact in Reader(facts).filter(|fact| fact.tag == LIST).take(100) {
        let mut fact = fact.inside();
        if fact.one(OID).is_some_and(|oid| mine(oid.body)) {
            found.extend(fact.one(SET).into_iter().flat_map(|set| set.inside().take(10)).map(|item| item.whole));
        }
    }
    found.into_iter()
}

impl<'a> Signature<'a> {
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let mut outer = list(bytes)?;
        outer.one(OID).filter(|oid| oid.body == SIGNED)?;
        let mut all = list(outer.one(part(0))?.body)?;
        all.one(NUMBER)?;
        all.one(SET)?;
        let mut about = all.one(LIST)?.inside();
        let kind = about.one(OID)?.body;
        let content = about.one(part(0))?.inside().next()?.body;
        let certs = all.one(part(0)).into_iter().flat_map(|certs| certs.inside().take(MOST)).map(|cert| cert.whole).collect();
        all.one(part(1));
        let mut signers = all.one(SET)?.inside();
        let signer = signers.one(LIST)?.inside();
        // Windows programs have one signer, and more would leave it open whose name counts.
        if signers.next().is_some() {
            return None;
        }
        Self::by(signer, kind, content, certs)
    }

    fn by(mut signer: Reader<'a>, kind: &'a [u8], content: &'a [u8], certs: Vec<&'a [u8]>) -> Option<Self> {
        signer.one(NUMBER)?;
        let mut who = signer.one(LIST)?.inside();
        let (issuer, serial) = (who.one(LIST)?.whole, who.one(NUMBER)?.body);
        let sum = Sum::read(signer.one(LIST)?.inside().one(OID)?.body);
        let facts = signer.one(part(0))?.body;
        let is_pss = signer.one(LIST)?.inside().one(OID)?.body == PSS;
        let made = signer.one(BYTES)?.body;
        let notes = signer.one(part(1)).map_or(&[][..], |notes| notes.body);
        Some(Signature { kind, content, certs, issuer, serial, sum, facts, is_pss, made, notes })
    }

    /// Whose it is, when the signature is right. An error says why not.
    fn signer(&self) -> Result<Cert<'a>, Maker> {
        let sum = self.sum.ok_or(Maker::Unknown)?;
        let cert = self.certs.iter().filter_map(|cert| Cert::read(cert)).find(|cert| cert.serial == self.serial && cert.issuer == self.issuer).ok_or(Maker::Broken)?;
        let mut sums = value(self.facts, SUM_OF_CONTENT);
        let (written, more) = (sums.next().ok_or(Maker::Broken)?, sums.next());
        let is_same = Reader(written).one(BYTES).is_some_and(|written| written.body == sum.of(self.content).as_ref());
        // A note on a signature does not have to say what it is about.
        let is_kind = value(self.facts, KIND_OF_CONTENT).next().map_or(self.kind == DATA, |kind| Reader(kind).one(OID).is_some_and(|kind| kind.body == self.kind));
        if !is_same || !is_kind || more.is_some() {
            return Err(Maker::Broken);
        }
        // They lie here as "[0]", but were signed as what they are, a set.
        match cert.signed(sum, self.is_pss, &write(SET, self.facts), self.made) {
            Some(true) => Ok(cert),
            Some(false) => Err(Maker::Broken),
            None => Err(Maker::Unknown),
        }
    }

    /// When it was made, if somebody trusted has written that down.
    fn moment(&self, roots: &[CertificateDer]) -> Option<u64> {
        let new = value(self.notes, TIME_NOTE).take(3).find_map(|note| {
            let note = Signature::read(note).filter(|note| note.kind == MOMENT)?;
            let mut about = list(note.content)?;
            about.one(NUMBER)?;
            about.one(OID)?;
            let mut stamp = about.one(LIST)?.inside();
            let sum = Sum::read(stamp.one(LIST)?.inside().one(OID)?.body)?;
            if stamp.one(BYTES)?.body != sum.of(self.made).as_ref() {
                return None;
            }
            about.one(NUMBER)?;
            note.good_at(seconds(about.one(TIME)?.body)?, roots)
        });
        new.or_else(|| {
            value(self.notes, COUNTER).take(3).find_map(|note| {
                let note = Signature::by(list(note)?, DATA, self.made, self.certs.clone())?;
                let when = value(note.facts, WHEN).next().and_then(|when| Reader(when).next())?;
                note.good_at(if when.tag == SHORT_TIME { seconds_of_short(when.body)? } else { seconds(when.body)? }, roots)
            })
        })
    }

    /// The time, when this is the signature of a clock that was trusted then.
    fn good_at(&self, time: u64, roots: &[CertificateDer]) -> Option<u64> {
        let cert = self.signer().ok()?;
        is_trusted(&cert, &self.certs, roots, time, SIGNS_TIME).then_some(time)
    }

    /// The sum of the program that was signed.
    fn sum_of_program(&self) -> Option<(Option<Sum>, &'a [u8])> {
        if self.kind != PROGRAM {
            return None;
        }
        let mut about = Reader(self.content);
        about.one(LIST)?;
        let mut sum = about.one(LIST)?.inside();
        Some((Sum::read(sum.one(LIST)?.inside().one(OID)?.body), sum.one(BYTES)?.body))
    }

    /// `sum_of` adds up the file in the way of its kind.
    fn check(&self, sum_of: &dyn Fn(Sum) -> Option<Vec<u8>>, roots: &[CertificateDer], now: u64) -> Maker {
        let Some((sum, written)) = self.sum_of_program() else { return Maker::Broken };
        let Some(sum) = sum else { return Maker::Unknown };
        match sum_of(sum) {
            Some(real) if real == written => {}
            Some(_) => return Maker::Broken,
            None => return Maker::Unknown,
        }
        let cert = match self.signer() {
            Ok(cert) => cert,
            Err(why) => return why,
        };
        let time = self.moment(roots).filter(|time| *time <= now).unwrap_or(now);
        match cert.name().filter(|_| is_trusted(&cert, &self.certs, roots, time, SIGNS_CODE)) {
            Some(name) => Maker::Known(name),
            None => Maker::Unknown,
        }
    }
}

/// "20240229120000Z" or "20240229120000.5Z" as seconds since 1970.
fn seconds(text: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(text).ok()?.strip_suffix('Z')?;
    let digits = text.split('.').next().filter(|digits| digits.len() == 14 && digits.bytes().all(|digit| digit.is_ascii_digit()))?;
    let part = |from: usize, to: usize| digits[from..to].parse::<u64>().ok();
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    let (hour, minute, second) = (part(8, 10)?, part(10, 12)?, part(12, 14)?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // The year begins with March here, so the odd day is its last one.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The same with two digits for the year: "240229120000Z". They stand for 1950 to 2049.
fn seconds_of_short(text: &[u8]) -> Option<u64> {
    let century: &[u8] = if text.first()? < &b'5' { b"20" } else { b"19" };
    seconds(&[century, text].concat())
}

/// What the signatures in these bytes say about a program. There can be a second one inside the
/// first: many programs have one for old computers and one for others.
pub fn maker(bytes: &[u8], sum_of: &dyn Fn(Sum) -> Option<Vec<u8>>, roots: &[CertificateDer], now: u64) -> Maker {
    let Some(first) = Signature::read(bytes) else { return Maker::Broken };
    let mut all = vec![first.check(sum_of, roots, now)];
    all.extend(value(first.notes, SECOND).take(3).map(|bytes| Signature::read(bytes).map_or(Maker::Broken, |one| one.check(sum_of, roots, now))));
    if all.contains(&Maker::Broken) {
        return Maker::Broken;
    }
    all.into_iter().find(|one| matches!(one, Maker::Known(_))).unwrap_or(Maker::Unknown)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair};

    pub struct Trial {
        issuer: Issuer<'static, KeyPair>,
        root: CertificateDer<'static>,
    }

    pub const NOW: u64 = 1_790_000_000;
    const SHA256: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 1];

    fn algorithm(oid: &[u8]) -> Vec<u8> {
        write(LIST, &write(OID, oid))
    }

    fn fact(name: &[u8], value: &[u8]) -> Vec<u8> {
        write(LIST, &[write(OID, name), write(SET, value)].concat())
    }

    impl Trial {
        pub fn new() -> Self {
            let mut wish = CertificateParams::default();
            wish.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            wish.distinguished_name.push(DnType::CommonName, "Root of the test");
            let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
            let root = wish.self_signed(&key).unwrap().der().clone();
            Trial { issuer: Issuer::new(wish, key), root }
        }

        pub fn roots(&self) -> [CertificateDer<'static>; 1] {
            [self.root.clone()]
        }

        /// A certificate with the years in which it is good.
        fn cert(&self, name: &str, purpose: ExtendedKeyUsagePurpose, years: (i32, i32)) -> (Vec<u8>, KeyPair) {
            let mut wish = CertificateParams::default();
            wish.distinguished_name = rcgen::DistinguishedName::new();
            wish.distinguished_name.push(DnType::OrganizationName, name);
            wish.extended_key_usages = vec![purpose];
            wish.not_before = rcgen::date_time_ymd(years.0, 1, 1);
            wish.not_after = rcgen::date_time_ymd(years.1, 1, 1);
            let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
            (wish.signed_by(&key, &self.issuer).unwrap().der().to_vec(), key)
        }

        /// `notes` gets the signature and gives what is put in after it.
        fn sign(&self, (cert, key): &(Vec<u8>, KeyPair), kind: &[u8], content: &[u8], notes: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
            use rcgen::SigningKey;
            let read = Cert::read(cert).unwrap();
            // The content has a type and a length, and only what is inside counts.
            let inside = Reader(content).next().unwrap().body;
            let facts = [fact(KIND_OF_CONTENT, &write(OID, kind)), fact(SUM_OF_CONTENT, &write(BYTES, Sum::Sha256.of(inside).as_ref()))].concat();
            let made = key.sign(&write(SET, &facts)).unwrap();
            let who = write(LIST, &[read.issuer.to_vec(), write(NUMBER, read.serial)].concat());
            let notes = notes(&made);
            let signer = [write(NUMBER, &[1]), who, algorithm(SHA256), write(part(0), &facts), algorithm(&[0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 2]), write(BYTES, &made), if notes.is_empty() { notes } else { write(part(1), &notes) }].concat();
            let about = write(LIST, &[write(OID, kind), write(part(0), content)].concat());
            let all = [write(NUMBER, &[1]), write(SET, &algorithm(SHA256)), about, write(part(0), cert), write(SET, &write(LIST, &signer))].concat();
            write(LIST, &[write(OID, SIGNED), write(part(0), &write(LIST, &all))].concat())
        }

        fn program(sum: &[u8]) -> Vec<u8> {
            write(LIST, &[write(LIST, &write(OID, &[1, 2])), write(LIST, &[algorithm(SHA256), write(BYTES, sum)].concat())].concat())
        }

        /// A signature of "Good Makers" for a program with this sum.
        pub fn signature(&self, sum: &[u8]) -> Vec<u8> {
            self.sign(&self.cert("Good Makers", ExtendedKeyUsagePurpose::CodeSigning, (2020, 2040)), PROGRAM, &Self::program(sum), |_| Vec::new())
        }

        /// The certificate is over, but a note says that it was signed in time.
        fn old_signature(&self, sum: &[u8], stamp: ExtendedKeyUsagePurpose, when: &str) -> Vec<u8> {
            let clock = self.cert("Clock", stamp, (2010, 2030));
            self.sign(&self.cert("Old Makers", ExtendedKeyUsagePurpose::CodeSigning, (2015, 2018)), PROGRAM, &Self::program(sum), |made| {
                let imprint = write(LIST, &[algorithm(SHA256), write(BYTES, Sum::Sha256.of(made).as_ref())].concat());
                let about = write(LIST, &[write(NUMBER, &[1]), write(OID, &[1, 2]), imprint, write(NUMBER, &[5]), write(TIME, when.as_bytes())].concat());
                fact(TIME_NOTE, &self.sign(&clock, MOMENT, &write(BYTES, &about), |_| Vec::new()))
            })
        }
    }

    /// The older kind of note.
    fn countersigned(trial: &Trial, sum: &[u8], when: &str) -> Vec<u8> {
        let (clock, own) = (trial.cert("Clock", ExtendedKeyUsagePurpose::TimeStamping, (2010, 2030)), trial.cert("Old Makers", ExtendedKeyUsagePurpose::CodeSigning, (2015, 2018)));
        let both = ([own.0.clone(), clock.0.clone()].concat(), own.1);
        trial.sign(&both, PROGRAM, &Trial::program(sum), |made| {
            use rcgen::SigningKey;
            let read = Cert::read(&clock.0).unwrap();
            let facts = [fact(WHEN, &write(SHORT_TIME, when.as_bytes())), fact(SUM_OF_CONTENT, &write(BYTES, Sum::Sha256.of(made).as_ref()))].concat();
            let who = write(LIST, &[read.issuer.to_vec(), write(NUMBER, read.serial)].concat());
            let signature = clock.1.sign(&write(SET, &facts)).unwrap();
            fact(COUNTER, &write(LIST, &[write(NUMBER, &[1]), who, algorithm(SHA256), write(part(0), &facts), algorithm(&[1, 2]), write(BYTES, &signature)].concat()))
        })
    }

    #[test]
    fn the_older_kind_of_note_counts_too() {
        let trial = Trial::new();
        let check = |when| look(&countersigned(&trial, &[7; 32], when), &[7; 32], &trial.roots());
        assert_eq!(check("170601120000Z"), Maker::Known("Old Makers".into()));
        assert_eq!(check("190601120000Z"), Maker::Unknown);
        assert_eq!((seconds_of_short(b"240229120000Z"), seconds_of_short(b"")), (Some(1_709_208_000), None));
    }

    fn look(bytes: &[u8], real: &[u8], roots: &[CertificateDer]) -> Maker {
        maker(bytes, &|_| Some(real.to_vec()), roots, NOW)
    }

    #[test]
    fn a_name_needs_the_right_file_and_a_trusted_root() {
        let (trial, other) = (Trial::new(), Trial::new());
        let signature = trial.signature(&[7; 32]);
        assert_eq!(look(&signature, &[7; 32], &trial.roots()), Maker::Known("Good Makers".into()));
        assert_eq!(look(&signature, &[8; 32], &trial.roots()), Maker::Broken);
        assert_eq!(look(&signature, &[7; 32], &other.roots()), Maker::Unknown);
        assert_eq!(look(&signature, &[7; 32], &[]), Maker::Unknown);
        assert_eq!(look(b"nothing", &[7; 32], &trial.roots()), Maker::Broken);
    }

    #[test]
    fn a_certificate_for_something_else_does_not_count() {
        let trial = Trial::new();
        let server = trial.cert("Web Site", ExtendedKeyUsagePurpose::ServerAuth, (2020, 2040));
        let signature = trial.sign(&server, PROGRAM, &Trial::program(&[7; 32]), |_| Vec::new());
        assert_eq!(look(&signature, &[7; 32], &trial.roots()), Maker::Unknown);
    }

    #[test]
    fn a_note_about_the_time_keeps_an_old_signature_good() {
        let trial = Trial::new();
        let check = |purpose, when| look(&trial.old_signature(&[7; 32], purpose, when), &[7; 32], &trial.roots());
        assert_eq!(check(ExtendedKeyUsagePurpose::TimeStamping, "20170601120000Z"), Maker::Known("Old Makers".into()));
        assert_eq!(check(ExtendedKeyUsagePurpose::TimeStamping, "20190601120000Z"), Maker::Unknown, "signed too late");
        assert_eq!(check(ExtendedKeyUsagePurpose::CodeSigning, "20170601120000Z"), Maker::Unknown, "not a clock");
    }

    #[test]
    fn no_changed_byte_gives_another_name() {
        let trial = Trial::new();
        let whole = trial.signature(&[7; 32]);
        for at in 0..whole.len() {
            let mut bad = whole.clone();
            bad[at] ^= 0x55;
            for bytes in [&bad[..], &whole[..at]] {
                if let Maker::Known(name) = look(bytes, &[7; 32], &trial.roots()) {
                    assert_eq!(name, "Good Makers", "byte {at}");
                }
            }
        }
    }

    #[test]
    fn times_are_read() {
        assert_eq!(seconds(b"19700101000000Z"), Some(0));
        assert_eq!(seconds(b"20240229120000.25Z"), Some(1_709_208_000));
        for bad in [&b"20240229120000"[..], b"2024022912Z", b"20241329120000Z", b"2024022912000xZ", b""] {
            assert_eq!(seconds(bad), None);
        }
    }
}
