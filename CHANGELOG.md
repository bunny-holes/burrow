# Changelog

Changes to Burrow that people or other apps see, newest first. The form is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions are
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). A change that breaks something says so in bold, with how
to move.

## [Unreleased]

Burrow 2.0, the new Rust app on the `next` branch, has not been released yet.

### Changed

- Burrow takes saseon 0.4.0 (`bd1145e`), in the app and in the draft. 0.4.0 releases the changes Burrow already took
  from saseon's `main` below (#26, #27, #30), so nothing Burrow draws changes with it. (#32)
- The look of the window is checked by text the tests keep instead of pictures beside the draft: the contrast of the
  colours Burrow picks on saseon's tokens, and every Library story's accessibility tree, boxes and scene in light and
  dark, drawn with no GPU and no window. Pictures beside the draft are made only for the last comparison before a
  release. saseon's `test-support` feature is taken in the tests only. (#26)
- Lines, rings and marks stand out more against the panels. Burrow takes saseon's `main` at `3e40036`, in the app and
  in the draft: `hair` is surface 500 in both looks (`#88888e`, was `#a1a1a1` in light and `#65656b` in dark), the
  light accent is a step darker (`#ed5f1e`, was `#f16222`), and the faint rings (offline, set aside) keep 75% of their
  colour instead of 60%. An ignored computer's ring is drawn in `muted` instead of `hair`. (#26)
- Every colour Burrow picks on saseon's tokens now has the contrast WCAG 2.2 asks, in light and dark, in the app and in
  the draft. Burrow takes saseon's `main` at `68c0305`, where light `muted` is a step darker (`#5a5a5f`, was
  `#65656b`). On `panel2` the accent's marks (the open tab's bar, a free cell, a live join, a board card's focus ring
  and brackets) are primary 600 in light (`#d54e19`), and the log's count of warnings, the accent as text, is primary
  700 in light (`#b13c16`); dark keeps the accent. An ignored computer's name is `muted` instead of `hair`, a join
  that is down is `muted` at 75% instead of `hair`, and a taken cell's hatching is `muted` at 80% instead of 55%.
  (#27)
- Burrow follows the `main` branch of saseon and jeopseon instead of their tags, in `Cargo.toml` and in the draft's
  `design/package.json`; the locks keep the commit. This takes saseon 0.3.1, which changes nothing Burrow draws. (#22)
- Computers nearby are told about this one and found through the `discovery` module of
  [jeopseon](https://github.com/bunny-holes/jeopseon), which wraps the same mDNS crate as before (mdns-sd 0.22). The
  service and its TXT stay the same, so builds from before and after find each other. A record that breaks a rule of
  DNS-SD, such as a control character in a TXT value, is no longer heard. (#20)
- A computer nearby is also dialed on the IPv6 link-local addresses it was heard on, through the interface each was
  heard on, after its other addresses; one heard only on link-local addresses is heard and dialed too. This takes
  jeopseon's `main` at `aa9350c`: its advertiser and browser share one mDNS daemon instead of running one each, and
  this computer no longer tells its own IPv6 link-local addresses, which mdns-sd told on every interface, not only
  their own. So two Burrow computers still reach each other on IPv4 or on IPv6 that is not link-local. (#24)

### Fixed

- The log no longer has GPUI's "RefCell already borrowed" error each time Burrow starts, nor when the debug window
  opens. On macOS the desk window and the debug window now open hidden, their system frame comes off once GPUI has
  finished opening them, and then they show, so the resize that taking the frame off makes reaches GPUI. Nothing is
  drawn differently. (#38)
- A screen reader reads the plain lines it used to skip: the name in the title bar, the version in the footer, the
  debug window's title, and on the Settings page the name over the port choice, the range box's dash while there is no
  port, and the names over the two number fields. GPUI 0.3.0 puts no plain text in the accessibility tree, so each of
  these lines is now wrapped in saseon's `a11y::static_text`, and a line drawn in capitals is read in sentence case.
  Burrow takes saseon's `main` at `3348cc0`, where the ask dialog reads its detail under its title too. Nothing is
  drawn differently. (#30)

[Unreleased]: https://github.com/bunny-holes/burrow/commits/next
