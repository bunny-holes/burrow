# Changelog

Changes to Burrow that people or other apps see, newest first. The form is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions are
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). A change that breaks something says so in bold, with how
to move.

## [Unreleased]

Burrow 2.0, the new Rust app on the `next` branch, has not been released yet.

### Changed

- Burrow follows the `main` branch of saseon and jeopseon instead of their tags, in `Cargo.toml` and in the draft's
  `design/package.json`; the locks keep the commit. This takes saseon 0.3.1, which changes nothing Burrow draws. (#22)
- Computers nearby are told about this one and found through the `discovery` module of
  [jeopseon](https://github.com/bunny-holes/jeopseon), which wraps the same mDNS crate as before (mdns-sd 0.22). The
  service and its TXT stay the same, so builds from before and after find each other. A record that breaks a rule of
  DNS-SD, such as a control character in a TXT value, is no longer heard, and neither is one whose only addresses are
  link-local IPv6, which cannot be dialed without the interface they were heard on. (#20)

[Unreleased]: https://github.com/bunny-holes/burrow/commits/next
