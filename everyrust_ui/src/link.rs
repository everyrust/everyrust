use thiserror::Error;
use url::Url;

/// A link that opened the app, or that came while it was open.
///
/// Give [`export_app!`](crate::export_app) an event for it, and look at the [`path`](Self::path):
///
/// ```
/// use everyrust_ui::Link;
///
/// fn tea(link: &Link) -> Option<&str> {
///     match link.path()[..] {
///         ["teas", id] => Some(id),
///         _ => None,
///     }
/// }
///
/// // The same screen, from a website and from a scheme of the app.
/// for url in ["https://tea.example.com/teas/mint", "teashop://teas/mint"] {
///     assert_eq!(tea(&url.parse().unwrap()), Some("mint"));
/// }
/// ```
///
/// **Anybody can make a link,** so it is not a wish of the user. Open a screen with it, but don't
/// buy, send or delete something, and expect any text in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    url: Url,
    path: Vec<String>,
    query: Vec<(String, String)>,
}

/// The text is not a whole URL, with a scheme such as `https:`.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[error("this is not a link")]
pub struct ParseLinkError;

impl Link {
    /// The parts between the slashes, without empty ones, and with `%20` as a space.
    ///
    /// For `https:` this is without the name of the website. A scheme of the app has no website,
    /// so in `teashop://teas/mint` the first part is `teas`.
    #[must_use]
    pub fn path(&self) -> Vec<&str> {
        self.path.iter().map(String::as_str).collect()
    }

    /// The first value with this name after the `?`.
    #[must_use]
    pub fn query(&self, name: &str) -> Option<&str> {
        let pair = self.query.iter().find(|(key, _)| key == name);
        pair.map(|(_, value)| value.as_str())
    }

    /// The whole link.
    #[must_use]
    pub fn url(&self) -> &str {
        self.url.as_str()
    }
}

impl std::str::FromStr for Link {
    type Err = ParseLinkError;

    fn from_str(url: &str) -> Result<Self, ParseLinkError> {
        let url = Url::parse(url).map_err(|_| ParseLinkError)?;
        let is_website = matches!(url.scheme(), "http" | "https");
        let host = url.host_str().filter(|_| !is_website);
        let parts = host.into_iter().chain(url.path().split('/'));
        let path = parts.filter(|part| !part.is_empty()).map(decode).collect();
        let query = url.query_pairs().into_owned().collect();
        Ok(Self { url, path, query })
    }
}

/// Text that is not UTF-8 gets replacement characters.
fn decode(part: &str) -> String {
    percent_encoding::percent_decode_str(part)
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(url: &str) -> Link {
        url.parse().unwrap()
    }

    #[test]
    fn a_path_has_no_empty_parts_and_is_readable() {
        let none: [&str; 0] = [];
        assert_eq!(link("https://example.com").path(), none);
        assert_eq!(link("https://example.com/a//b/").path(), ["a", "b"]);
        assert_eq!(
            link("https://example.com/gr%C3%BCn%20tee").path(),
            ["grün tee"]
        );
        // A slash in a part doesn't make two of it.
        assert_eq!(link("https://example.com/a%2Fb").path(), ["a/b"]);
        assert_eq!(link("https://example.com/%FF").path(), ["\u{fffd}"]);
    }

    #[test]
    fn a_scheme_of_the_app_has_no_website() {
        for url in [
            "shop://teas/mint",
            "shop:///teas/mint",
            "shop:/teas/mint",
            "shop:teas/mint",
        ] {
            assert_eq!(link(url).path(), ["teas", "mint"], "{url}");
        }
    }

    #[test]
    fn a_query_is_found_by_its_name() {
        let link = link("https://example.com/search?text=a+b%26c&text=d&empty=#part");
        assert_eq!(link.path(), ["search"]);
        assert_eq!(link.query("text"), Some("a b&c"));
        assert_eq!(link.query("empty"), Some(""));
        assert_eq!(link.query("other"), None);
    }

    #[test]
    fn a_text_without_a_scheme_is_no_link() {
        assert_eq!("teas/mint".parse::<Link>(), Err(ParseLinkError));
        assert_eq!("".parse::<Link>(), Err(ParseLinkError));
    }
}
