//! Every address RunApart opens, in one place. The project's own come from `Cargo.toml`, so they
//! follow the repository when it moves.

pub const PROJECT: &str = env!("CARGO_PKG_REPOSITORY");
pub const GUIDE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "#readme");
pub const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
pub const REQUEST_APP: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new?template=app-request.yml");
pub const PROBLEM: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new?template=problem.yml");
pub const LICENCE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/main/LICENSE");
pub const COMPANY: &str = "https://nexonictechnologies.com";
pub const DEVELOPER: &str = "https://shahrukhalid.com";
pub const ORGANISATION: &str = "https://github.com/nexonic-technologies";
