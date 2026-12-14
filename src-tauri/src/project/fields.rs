//! Validazione dei campi in ingresso: id, titoli, testi, date. Funzioni pure che
//! normalizzano (trim) e rifiutano con un `ValidationError` bilingue.

use crate::board::{valid_id, ID_MAX};
use crate::validate::{clip_chars, ErrorCode, ValidationError};
use chrono::NaiveDate;

/// Lunghezza massima di un titolo (caratteri).
pub const TITLE_MAX: usize = 120;
/// Lunghezza massima di un testo lungo: descrizione, corpo, contesto, decisione, alternative.
pub const TEXT_MAX: usize = 10_000;
/// Lunghezza massima del motivo di una proposta o di una ripianificazione.
pub const REASON_MAX: usize = 2_000;

/// Lunghezza di una data `YYYY-MM-DD` e posizioni dei suoi trattini.
const DATE_LEN: usize = 10;
const DATE_DASHES: [usize; 2] = [4, 7];
/// Caratteri di una data rifiutata citati nel messaggio.
const DATE_SHOWN_CHARS: usize = 20;

/// Id scelto da chi propone: la stessa regola dei task (`^[a-z0-9][a-z0-9-]{0,39}$`).
pub fn check_id(id: &str) -> Result<(), ValidationError> {
    if valid_id(id) {
        Ok(())
    } else {
        Err(ValidationError::new(ErrorCode::ProjectIdInvalid).value(id).max(ID_MAX))
    }
}

/// Testo obbligatorio: trim, 1..=`max` caratteri. `field` e' il nome del campo nel messaggio.
pub fn required(field: &str, text: &str, max: usize) -> Result<String, ValidationError> {
    let text = optional(field, text, max)?;
    if text.is_empty() {
        return Err(ValidationError::new(ErrorCode::ProjectFieldMissing).value(field));
    }
    Ok(text)
}

/// Testo facoltativo: trim, al massimo `max` caratteri (vuoto ammesso).
pub fn optional(field: &str, text: &str, max: usize) -> Result<String, ValidationError> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(ValidationError::new(ErrorCode::ProjectFieldTooLong).value(field).max(max));
    }
    Ok(text.to_string())
}

/// Titolo obbligatorio.
pub fn title(text: &str) -> Result<String, ValidationError> {
    required("title", text, TITLE_MAX)
}

/// Motivo obbligatorio (di una proposta o di una ripianificazione).
pub fn reason(field: &str, text: &str) -> Result<String, ValidationError> {
    required(field, text, REASON_MAX)
}

/// Data di calendario esistente nella forma esatta `YYYY-MM-DD`.
pub fn date(text: &str) -> Result<String, ValidationError> {
    let invalid = || ValidationError::new(ErrorCode::ProjectDateInvalid).value(clip_chars(text, DATE_SHOWN_CHARS));
    let bytes = text.as_bytes();
    let shaped = bytes.len() == DATE_LEN
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| if DATE_DASHES.contains(&i) { *b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return Err(invalid());
    }
    let year = text[..4].parse().map_err(|_| invalid())?;
    let month = text[5..7].parse().map_err(|_| invalid())?;
    let day = text[8..].parse().map_err(|_| invalid())?;
    NaiveDate::from_ymd_opt(year, month, day).ok_or_else(invalid)?;
    Ok(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_the_task_rule() {
        for ok in ["a", "m1", "auth-v2", &"x".repeat(ID_MAX)] {
            assert!(check_id(ok).is_ok(), "{ok}");
        }
        for bad in ["", "-a", "A", "a_b", "a b", "è", &"x".repeat(ID_MAX + 1)] {
            assert_eq!(check_id(bad).unwrap_err().code(), ErrorCode::ProjectIdInvalid, "{bad}");
        }
    }

    #[test]
    fn texts_are_trimmed_and_bounded_in_characters() {
        assert_eq!(title("  Rilascio  ").unwrap(), "Rilascio");
        assert_eq!(title(" ").unwrap_err().code(), ErrorCode::ProjectFieldMissing);
        assert!(title(&"è".repeat(TITLE_MAX)).is_ok());
        let e = title(&"è".repeat(TITLE_MAX + 1)).unwrap_err();
        assert_eq!(e.message_en(), format!("title is too long (max {TITLE_MAX} characters)"));
        assert_eq!(optional("body", "  ", TEXT_MAX).unwrap(), "");
        assert_eq!(reason("reason", "").unwrap_err().message_en(), "reason is missing");
    }

    #[test]
    fn dates_must_exist_and_have_the_exact_shape() {
        for ok in ["2027-01-31", "2028-02-29"] {
            assert_eq!(date(ok).unwrap(), ok);
        }
        for bad in
            ["2027-02-29", "2027-13-01", "2027-1-05", "27-01-01", "2027/01/01", "2027-01-01 ", "", "２０２７-01-01"]
        {
            assert_eq!(date(bad).unwrap_err().code(), ErrorCode::ProjectDateInvalid, "{bad}");
        }
    }
}
