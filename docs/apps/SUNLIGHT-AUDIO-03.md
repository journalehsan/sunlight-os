# SUNLIGHT-AUDIO-03 · Native Audio Mixer and Desktop Integration

Read-only proposal. No UI or service activation in AUDIO-02.

1. Resolve the AUDIO-02 native gates and synchronized media prerequisites.
   Add a session-scoped change wait with bounded coalescing and restart
   detection. Use the same AudioClient in both desktop surfaces.
2. Build a reusable Sunlight UI stream list. Snapshot on attach, reconcile
   by service generation and sequence, discard stale replies and detach
   on lock or session switch. Resolve verified application names and icons
   through shared providers. Use a generic icon for unknown images and
   label gateway streams honestly. Keep media titles descriptive only.
3. Put full playback, master and input/output device settings in Control
   Panel. Preserve the separate microphone permission flow. Vortex Shell
   shows compact master and active stream controls and links to the panel.
   Coalesce slider writes, confirm the final setting and refresh both
   surfaces after external changes. Never open capture to paint a meter.
4. Use theme tokens, semantic icons, keyboard focus, accessible labels,
   light and dark themes and English and Persian strings with RTL layout.
   Consider opt-in peak meters only while visible, capped at 10 Hz.
5. Qualify simultaneous clients, close during drag, hot removal, stale
   generations, revocation, restart, low resolution, localization, idle CPU,
   memory and repaint budgets in the isolated VM. Preserve separate evidence
   for actual playback, capture privacy and application identity.
