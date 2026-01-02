use core::fmt;
use std::fmt::{Display, Formatter};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    MissingPermissions,
    Rkyv(rkyv::rancor::Error),
    Io(std::io::Error),
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        match value.kind() {
            std::io::ErrorKind::PermissionDenied => Self::MissingPermissions,
            _ => Self::Io(value),
        }
    }
}

impl From<rkyv::rancor::Error> for Error {
    fn from(value: rkyv::rancor::Error) -> Self {
        Self::Rkyv(value)
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingPermissions => {
                write!(
                    f,
                    "Missing permissions to create a file or access the filesystem"
                )
            }
            Error::Rkyv(inner) => {
                write!(f, "Rkyv: {}", inner)
            }
            Error::Io(inner) => {
                write!(f, "IO: {}", inner)
            }
        }
    }
}

impl std::error::Error for Error {}
