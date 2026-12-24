//! Encrypted connections between devices. Nobody signs the certificates of phones, so a device is
//! known by the certificate it had when the user linked it.

use super::keys::{hex, sha256, Keys};
use crate::mail::net::provider;
use crate::run::Answer;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::Resumption;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{NoServerSessionStorage, ParsedCertificate};
use rustls::{CertificateError, ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection, SignatureScheme};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::Arc;
use std::time::Duration;

/// Who may be at the other end.
#[derive(Clone, Debug)]
pub enum Trust {
    /// A device that is not linked yet. It can only ask for that.
    Anybody,
    Certificate(Vec<u8>),
    /// The hash of a certificate, as LocalSend tells it.
    Hash(String),
}

impl Trust {
    fn check(&self, certificate: &[u8]) -> Result<(), Error> {
        let good = match self {
            Trust::Anybody => true,
            Trust::Certificate(known) => known == certificate,
            Trust::Hash(hash) => hash.eq_ignore_ascii_case(&hex(&sha256(&[certificate]))),
        };
        if good { Ok(()) } else { Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)) }
    }
}

#[derive(Debug)]
struct Check {
    trust: Trust,
    provider: Arc<CryptoProvider>,
}

type Signed = Result<HandshakeSignatureValid, Error>;

impl Check {
    fn new(trust: Trust) -> Arc<Check> {
        Arc::new(Check { trust, provider: provider() })
    }

    /// Whoever shows a certificate also has to own its key.
    fn signed12(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        verify_tls12_signature(message, certificate, signature, &self.provider.signature_verification_algorithms)
    }

    fn signed13(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        verify_tls13_signature(message, certificate, signature, &self.provider.signature_verification_algorithms)
    }

    fn schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

impl ServerCertVerifier for Check {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        self.trust.check(certificate).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        self.signed12(message, certificate, signature)
    }

    fn verify_tls13_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        self.signed13(message, certificate, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

impl ClientCertVerifier for Check {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(&self, certificate: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, Error> {
        self.trust.check(certificate).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        self.signed12(message, certificate, signature)
    }

    fn verify_tls13_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> Signed {
        self.signed13(message, certificate, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

fn mine(keys: &Keys) -> (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>) {
    let key = PrivatePkcs8KeyDer::from(keys.key.clone());
    (vec![CertificateDer::from(keys.certificate.clone())], PrivateKeyDer::Pkcs8(key))
}

fn words(error: Error) -> String {
    format!("The connection was not encrypted: {error}")
}

/// The side that begins to encrypt. It shows its own certificate too.
pub fn client(keys: &Keys, trust: Trust, address: IpAddr) -> Answer<Connection> {
    let (certificate, key) = mine(keys);
    let mut settings = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(words)?
        .dangerous()
        .with_custom_certificate_verifier(Check::new(trust))
        .with_client_auth_cert(certificate, key)
        .map_err(words)?;
    // Every connection proves again who it is.
    settings.resumption = Resumption::disabled();
    let name = ServerName::IpAddress(address.into());
    ClientConnection::new(Arc::new(settings), name).map(Connection::Client).map_err(words)
}

/// The other side. With `ask` the other end has to show its certificate.
pub fn server(keys: &Keys, trust: Trust, ask: bool) -> Answer<Connection> {
    let (certificate, key) = mine(keys);
    let settings = ServerConfig::builder_with_provider(provider()).with_safe_default_protocol_versions().map_err(words)?;
    let settings = if ask { settings.with_client_cert_verifier(Check::new(trust)) } else { settings.with_no_client_auth() };
    let mut settings = settings.with_single_cert(certificate, key).map_err(words)?;
    settings.session_storage = Arc::new(NoServerSessionStorage {});
    settings.send_tls13_tickets = 0;
    ServerConnection::new(Arc::new(settings)).map(Connection::Server).map_err(words)
}

/// Finishes the first part of a connection and returns the certificate of the other end.
pub fn shake_hands(session: &mut Connection, socket: &mut TcpStream) -> Answer<Vec<u8>> {
    while session.is_handshaking() {
        session.complete_io(socket).map_err(|error| format!("The connection was not encrypted: {error}"))?;
    }
    let certificate = session.peer_certificates().and_then(<[_]>::first);
    Ok(certificate.map(|certificate| certificate.to_vec()).unwrap_or_default())
}

/// An encrypted connection for a file or for HTTP: it reads and writes like a file.
pub struct Pipe {
    session: Connection,
    socket: TcpStream,
}

impl Pipe {
    /// Returns the certificate of the other end too.
    pub fn open(mut session: Connection, mut socket: TcpStream) -> Answer<(Pipe, Vec<u8>)> {
        let certificate = shake_hands(&mut session, &mut socket)?;
        Ok((Pipe { session, socket }, certificate))
    }

    /// Says that everything was sent, and waits for a moment until the other side leaves too.
    pub fn finish(mut self) {
        self.session.send_close_notify();
        let _ = self.flush();
        let _ = self.socket.shutdown(Shutdown::Write);
        let _ = self.socket.set_read_timeout(Some(Duration::from_secs(5)));
        let mut rest = [0; 512];
        while matches!(self.read(&mut rest), Ok(1..)) {}
    }
}

impl Read for Pipe {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        loop {
            match self.session.reader().read(bytes) {
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                result => return result,
            }
            self.session.read_tls(&mut self.socket)?;
            self.session.process_new_packets().map_err(std::io::Error::other)?;
            self.flush()?;
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let size = self.session.writer().write(bytes)?;
        self.flush()?;
        Ok(size)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        while self.session.wants_write() {
            self.session.write_tls(&mut self.socket)?;
        }
        Ok(())
    }
}

/// The code that both devices show while they are linked. It is only the same on both when nobody
/// is between them.
pub fn code(mine: &[u8], other: &[u8], time: Option<u64>) -> Answer<String> {
    let key = |certificate: &[u8]| {
        let certificate = CertificateDer::from(certificate);
        let parsed = ParsedCertificate::try_from(&certificate).map_err(|_| "The certificate of the device cannot be read")?;
        Ok::<_, String>(parsed.subject_public_key_info().as_ref().to_vec())
    };
    let (mine, other) = (key(mine)?, key(other)?);
    let (first, second) = if mine < other { (other, mine) } else { (mine, other) };
    let time = time.map(|time| time.to_string()).unwrap_or_default();
    Ok(hex(&sha256(&[&first, &second, time.as_bytes()])[..4]).to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn meet(trust_of_client: Trust, trust_of_server: Trust, one: &Arc<Keys>, two: &Arc<Keys>) -> (bool, bool) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = door.local_addr().unwrap();
        let keys = Arc::clone(two);
        let other = std::thread::spawn(move || {
            let mut socket = door.accept().unwrap().0;
            let mut session = server(&keys, trust_of_server, true).unwrap();
            shake_hands(&mut session, &mut socket)
        });
        let mut socket = TcpStream::connect(address).unwrap();
        let mut session = client(one, trust_of_client, address.ip()).unwrap();
        let seen = shake_hands(&mut session, &mut socket);
        drop(socket);
        let other = other.join().unwrap();
        (seen.is_ok_and(|seen| seen == two.certificate), other.is_ok_and(|seen| seen == one.certificate))
    }

    #[test]
    fn only_the_known_device_gets_in() {
        let [one, two, three] = [(); 3].map(|()| Arc::new(Keys::new().unwrap()));
        let known = |keys: &Arc<Keys>| Trust::Certificate(keys.certificate.clone());
        assert_eq!(meet(Trust::Anybody, Trust::Anybody, &one, &two), (true, true));
        assert_eq!(meet(known(&two), known(&one), &one, &two), (true, true));
        assert!(!meet(known(&three), Trust::Anybody, &one, &two).0);
        assert!(!meet(Trust::Anybody, known(&three), &one, &two).1);
        let hash = hex(&sha256(&[&two.certificate])).to_uppercase();
        assert!(meet(Trust::Hash(hash), Trust::Anybody, &one, &two).0);
    }

    #[test]
    fn both_sides_show_the_same_code() {
        let [one, two] = [(); 2].map(|()| Keys::new().unwrap());
        let ours = code(&one.certificate, &two.certificate, Some(1_750_000_000)).unwrap();
        assert_eq!(ours, code(&two.certificate, &one.certificate, Some(1_750_000_000)).unwrap());
        assert_ne!(ours, code(&one.certificate, &two.certificate, Some(1_750_000_001)).unwrap());
        assert_eq!(ours.len(), 8);
        assert!(code(b"nothing", &one.certificate, None).is_err());
    }
}
