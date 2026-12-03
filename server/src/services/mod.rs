mod constants {
    pub const AUTHENTICATE_USER_WITH: &str = "AuthenticateUser: with: ";
    pub const AUTHENTICATE_USER_SUCCESS: &str = "AuthenticateUser: Success: ";
    pub const AUTHENTICATE_USER_ERROR: &str = "AuthenticateUser: Error: ";

    pub const LOGOUT_USER_WITH: &str = "LogoutUser: with: ";
    pub const LOGOUT_USER_SUCCESS: &str = "LogoutUser: Success: ";

    pub const INVALID_LOGIN_PASSWORD: &str = "Invalid login or password";
    pub const INVALID_EXPIRED_TOKEN: &str = "Invalid or expired token";

    pub const CHARACTER_CREATION: &str = "AuthenticateUser: CreateCharacter: ";

    pub const MAX_LOGIN_LENGTH: usize = 32;
    pub const MAX_PASSWORD_LENGTH: usize = 128;
}

mod utils {
    use std::error::Error;
    use tonic::{metadata::MetadataMap, Status};

    pub fn login_from_metadata(metadata: MetadataMap) -> Result<String, Status> {
        Ok(metadata
            .get("login")
            .ok_or_else(|| Status::unauthenticated(""))?
            .to_str()
            .map_err(|err| Status::unauthenticated(err.to_string()))?
            .to_string())
    }

    /*
     ** Tonic report the client disconnection within Error.source
     ** because it's a broken pipe raised by the h2 crate
     ** Thereis a pending issue on github to have better integrated way to detect
     ** client disconnection / broken pipe.
     ** For now i have just redo the tricks from the tonic/examples/src/streaming/server.rs
     */
    pub fn match_for_io_error(err_status: &Status) -> Option<&std::io::Error> {
        let mut err: &(dyn Error + 'static) = err_status;
        loop {
            if let Some(io_err) = err.downcast_ref::<std::io::Error>() {
                return Some(io_err);
            }
            // h2::Error do not expose std::io::Error with `source()`
            // https://github.com/hyperium/h2/pull/462
            if let Some(h2_err) = err.downcast_ref::<h2::Error>() {
                if let Some(io_err) = h2_err.get_io() {
                    return Some(io_err);
                }
            }
            err = err.source()?;
        }
    }
}

pub mod authenticate;
pub mod chat;
pub mod entities;
