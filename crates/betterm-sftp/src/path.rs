use crate::SftpError;

/// Checks a path before it is sent to the server or opened on this system. An empty path and a path with a NUL
/// byte are refused, since neither is a path on either system. Other paths pass unchanged, and the server resolves
/// them. A relative remote path is relative to the login folder.
pub(crate) fn check(path: &str) -> Result<&str, SftpError> {
    if path.is_empty() || path.contains('\0') {
        Err(SftpError::InvalidPath)
    } else {
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_path_is_refused() {
        assert_eq!(check(""), Err(SftpError::InvalidPath));
    }

    #[test]
    fn a_path_with_a_nul_byte_is_refused() {
        assert_eq!(check("/home/user/a\0b"), Err(SftpError::InvalidPath));
        assert_eq!(check("\0"), Err(SftpError::InvalidPath));
    }

    #[test]
    fn absolute_relative_and_spaced_paths_pass_unchanged() {
        assert_eq!(check("/home/user"), Ok("/home/user"));
        assert_eq!(check("."), Ok("."));
        assert_eq!(check("docs/read me.txt"), Ok("docs/read me.txt"));
    }
}
