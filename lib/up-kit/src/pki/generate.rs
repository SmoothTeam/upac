// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::str::FromStr;

use der::DateTime;
use der::asn1::GeneralizedTime;
use der::pem::LineEnding;
use der::{Decode, DecodePem, Encode, EncodePem};

use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::{SECRET_KEY_LENGTH, Signature, SigningKey};

use rustix::rand::{GetRandomFlags, getrandom};

use x509_cert::builder::profile::BuilderProfile;
use x509_cert::builder::{Builder, CertificateBuilder, Result as BuilderResult};
use x509_cert::certificate::TbsCertificate;
use x509_cert::ext::pkix::{AuthorityKeyIdentifier, BasicConstraints, KeyUsage, KeyUsages, SubjectKeyIdentifier};
use x509_cert::ext::{Extension, ToExtension};
use x509_cert::name::Name;
use x509_cert::serial_number::SerialNumber;
use x509_cert::spki::SubjectPublicKeyInfoRef;
use x509_cert::time::{Time, Validity};
use x509_cert::{Certificate, SubjectPublicKeyInfo};

use super::error::PkiError;

use crate::layout::pki::certificate::{NAME_PREFIX, NOT_AFTER_YEAR, NOT_BEFORE_YEAR, ROOT_PATH_LENGTH, SERIAL_LENGTH};

pub trait Identity: Sized {
    fn to_bytes(&self) -> Result<SerializedIdentity, PkiError>;
    fn from_bytes(serialized: &SerializedIdentity) -> Result<Self, PkiError>;
    fn to_pem(&self) -> Result<PemIdentity, PkiError>;
    fn from_pem(pem: &PemIdentity) -> Result<Self, PkiError>;
}

pub struct SerializedIdentity {
    pub key_der: Vec<u8>,
    pub certificate_der: Vec<u8>,
}

pub struct PemIdentity {
    pub key_pem: String,
    pub certificate_pem: String,
}

pub struct RootIdentity(pub(crate) KeyedCertificate);

pub struct SigningIdentity(pub(crate) KeyedCertificate);

pub(crate) struct KeyedCertificate {
    pub(crate) signing_key: SigningKey,
    pub(crate) certificate: Certificate,
}

struct CertificateProfile {
    issuer: Name,
    subject: Name,
    is_authority: bool,
}

impl Identity for RootIdentity {
    fn to_bytes(&self) -> Result<SerializedIdentity, PkiError> {
        self.0.to_bytes()
    }

    fn from_bytes(serialized: &SerializedIdentity) -> Result<Self, PkiError> {
        KeyedCertificate::from_bytes(serialized).map(Self)
    }

    fn to_pem(&self) -> Result<PemIdentity, PkiError> {
        self.0.to_pem()
    }

    fn from_pem(pem: &PemIdentity) -> Result<Self, PkiError> {
        KeyedCertificate::from_pem(pem).map(Self)
    }
}

impl Identity for SigningIdentity {
    fn to_bytes(&self) -> Result<SerializedIdentity, PkiError> {
        self.0.to_bytes()
    }

    fn from_bytes(serialized: &SerializedIdentity) -> Result<Self, PkiError> {
        KeyedCertificate::from_bytes(serialized).map(Self)
    }

    fn to_pem(&self) -> Result<PemIdentity, PkiError> {
        self.0.to_pem()
    }

    fn from_pem(pem: &PemIdentity) -> Result<Self, PkiError> {
        KeyedCertificate::from_pem(pem).map(Self)
    }
}

impl KeyedCertificate {
    fn issue(common_name: &str, issuer: Option<&KeyedCertificate>) -> Result<Self, PkiError> {
        fn fill_random(buffer: &mut [u8]) -> Result<(), PkiError> {
            if getrandom(&mut *buffer, GetRandomFlags::empty())? != buffer.len() {
                return Err(PkiError::Generation);
            }

            Ok(())
        }

        fn start_of_year(year: u32) -> Result<Time, PkiError> {
            let year = u16::try_from(year).map_err(|_| PkiError::Generation)?;

            Ok(Time::GeneralTime(GeneralizedTime::from_date_time(DateTime::new(
                year, 1, 1, 0, 0, 0,
            )?)))
        }

        let mut seed = [0u8; SECRET_KEY_LENGTH];
        fill_random(&mut seed)?;
        let signing_key = SigningKey::from_bytes(&seed);

        let mut serial = [0u8; SERIAL_LENGTH as usize];
        fill_random(&mut serial)?;

        let subject = Name::from_str(&format!("{NAME_PREFIX}{common_name}"))?;

        let profile = CertificateProfile {
            issuer: issuer.map_or_else(
                || subject.clone(),
                |issuer| issuer.certificate.tbs_certificate().subject().clone(),
            ),
            subject,
            is_authority: issuer.is_none(),
        };

        let builder = CertificateBuilder::new(
            profile,
            SerialNumber::new(&serial)?,
            Validity::new(start_of_year(NOT_BEFORE_YEAR)?, start_of_year(NOT_AFTER_YEAR)?),
            SubjectPublicKeyInfo::from_key(&signing_key.verifying_key())?,
        )?;

        let signer = issuer.map_or(&signing_key, |issuer| &issuer.signing_key);
        let certificate = builder.build::<_, Signature>(signer)?;

        Ok(Self {
            signing_key,
            certificate,
        })
    }

    fn to_bytes(&self) -> Result<SerializedIdentity, PkiError> {
        Ok(SerializedIdentity {
            key_der: self.signing_key.to_pkcs8_der()?.as_bytes().to_vec(),
            certificate_der: self.certificate.to_der()?,
        })
    }

    fn from_bytes(serialized: &SerializedIdentity) -> Result<Self, PkiError> {
        Ok(Self {
            signing_key: SigningKey::from_pkcs8_der(&serialized.key_der)?,
            certificate: Certificate::from_der(&serialized.certificate_der)?,
        })
    }

    fn to_pem(&self) -> Result<PemIdentity, PkiError> {
        Ok(PemIdentity {
            key_pem: self.signing_key.to_pkcs8_pem(LineEnding::LF)?.to_string(),
            certificate_pem: self.certificate.to_pem(LineEnding::LF)?,
        })
    }

    fn from_pem(pem: &PemIdentity) -> Result<Self, PkiError> {
        Ok(Self {
            signing_key: SigningKey::from_pkcs8_pem(&pem.key_pem)?,
            certificate: Certificate::from_pem(pem.certificate_pem.as_bytes())?,
        })
    }
}

impl BuilderProfile for CertificateProfile {
    fn get_issuer(&self, _subject: &Name) -> Name {
        self.issuer.clone()
    }

    fn get_subject(&self) -> Name {
        self.subject.clone()
    }

    fn build_extensions(
        &self, spk: SubjectPublicKeyInfoRef<'_>, issuer_spk: SubjectPublicKeyInfoRef<'_>, tbs: &TbsCertificate,
    ) -> BuilderResult<Vec<Extension>> {
        let subject = tbs.subject();
        let mut extensions = Vec::new();

        let subject_key = SubjectKeyIdentifier::try_from(spk)?;
        let authority_key = SubjectKeyIdentifier::try_from(issuer_spk)?;

        extensions.push(subject_key.to_extension(subject, &extensions)?);
        extensions.push(
            AuthorityKeyIdentifier {
                key_identifier: Some(authority_key.0),
                ..Default::default()
            }
            .to_extension(subject, &extensions)?,
        );

        let (basic_constraints, key_usage) = if self.is_authority {
            (
                BasicConstraints {
                    ca: true,
                    path_len_constraint: u8::try_from(ROOT_PATH_LENGTH).ok(),
                },
                KeyUsage(KeyUsages::KeyCertSign | KeyUsages::CRLSign),
            )
        } else {
            (
                BasicConstraints {
                    ca: false,
                    path_len_constraint: None,
                },
                KeyUsage(KeyUsages::DigitalSignature.into()),
            )
        };

        extensions.push(basic_constraints.to_extension(subject, &extensions)?);
        extensions.push(key_usage.to_extension(subject, &extensions)?);

        Ok(extensions)
    }
}

pub fn generate_root(common_name: &str) -> Result<RootIdentity, PkiError> {
    KeyedCertificate::issue(common_name, None).map(RootIdentity)
}

pub fn generate_signing_cert(common_name: &str, root: &RootIdentity) -> Result<SigningIdentity, PkiError> {
    KeyedCertificate::issue(common_name, Some(&root.0)).map(SigningIdentity)
}
