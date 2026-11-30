// The one switch for showing card support: the unsupported badge, ", unsupported" in labels
// and the close-up's "Unsupported: … no effect yet". It is shown only with analysis, where it
// matters to the user (owner, 2026-11-29/30); the plain replay viewer doesn't show it.
// Analysis (M6) turns it on. It also decides whether the replay viewer loads the support data at all
// (`card-support.json`): without it, drafts don't say "Not yet reviewed" either (owner,
// 2026-11-29: replays don't need support until you analyse).
export const SHOW_SUPPORT = false
