# 07: Remember settings

**What to build:** Settings persist across launches in `settings.toml` and recent Scripts and per-Script positions in `state.json`, in the OS config directory. Click-through always starts off. File > Open Recent lists up to 10 Scripts. Reopening a Script offers "Resume from Section X?". A missing file falls back to defaults silently. A corrupt file is renamed to `*.bad`, defaults are used, and a notice is shown. A saved position that is off every display resets to top-centre.

**Blocked by:** 04, 06

**Status:** ready-for-agent

- [ ] A store trait with a file implementation, tested against a temp dir (round-trip, missing, corrupt → `.bad`)
- [ ] The recent list deduplicates, caps at 10, and puts the newest first (tests)
- [ ] Click-through is never restored as on (test)
- [ ] Off-screen detection is tested
