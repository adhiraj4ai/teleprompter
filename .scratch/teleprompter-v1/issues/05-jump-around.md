# 05: Jump around

**What to build:** During a Reading the presenter can go back or forward one paragraph, jump to the previous or next Section, and jump to the top. Each jump lands the target on the Reading line.

**Blocked by:** 02, 03

**Status:** ready-for-agent

- [ ] Jump targets are computed from block offsets in a pure function (tests at the edges: first, last, mid-paragraph)
- [ ] Jumps work in Playing, Paused and Finished. They are ignored during Countdown
- [ ] Buttons for each jump in the editor window controls
