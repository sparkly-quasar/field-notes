<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
# What the person running a server can and can't see

Field Notes can hold journals for several people on one computer, called the
server. This page is for anyone deciding whether to keep their journal on
someone else's server, and for anyone thinking of running one for a group. It
says what's protected, what isn't yet, and what would change that.

The short version: **the person running the server can't read your journal
through Field Notes, but you are still trusting them.** Your journal is
encrypted with your password, and the app gives them no way to open it. But
your password and your entries pass through their computer while you use it,
so someone with full control of that computer, the skill, and the intent could
get at them. Field Notes makes that harder and shorter. It can't make it
impossible yet.

## What's protected

- **Your journal is encrypted with a password only you choose,** on your own
  device. It's a separate file from everyone else's, so a mistake in one
  person's view can't show another person's entries.
- **The app has no way for the owner to open it.** Their screen shows your
  name, how many devices you've paired, and whether your journal is locked
  right now. Never entries, stats, substances or dates. There's no admin view
  and no command that opens a journal without its password.
- **Your phone can only ask for your journal.** Which journal a request reads
  comes from which device sent it, not from anything in the request.
- **Wrong passwords are slowed down,** so a stolen or borrowed phone can't be
  used to guess.
- **A PIN on your phone isn't a key on the server.** The server holds half of
  what's needed and your phone holds the other half. A few wrong PINs and the
  server forgets its half, so only your password works again.
- **A recovery code is yours alone.** If you have one, it lets you choose a new
  password when you've forgotten yours. It's shown once and never stored on the
  server. The server keeps a copy of your password locked with that code, which is
  no use to the owner without it. The code is long and random, so it can't be
  guessed. Whoever has both the code and one of your paired devices can open your
  journal.
- **Starting over opens nothing.** If you have no code, the owner can set your
  locked journal aside so you can begin a new one. They can't read the old one,
  and its password still opens it. It stays on their computer until they remove you.
- **Your journal locks itself.** You can lock it from your phone at any time
  (Settings, under your name). It also locks once nothing has read or written it
  for a while: 8 hours unless you choose 1 hour, 24 hours or "only on a
  restart".
- **Backups you download stay locked with the password you had then.** Nobody can
  reset it, including the owner, and a recovery code doesn't open a backup.
- **Tags between people stay out of storage.** A dose someone tags you in waits
  only in the program's memory, never on disk, so the owner can't look up who
  tagged whom with what. Who allows whom to tag them is saved, as pairs of ids.
- **Shared trip reports stay out of storage until they're accepted.** A trip
  report someone shares with you, or the record a sitter sends you, waits only in
  the program's memory and is gone after a restart. Once you accept it, it's in
  your own journal, locked with your password. The sender's journal notes who
  they sent which entry to and what you did with it, never the content. Who lets
  whom share is saved, as pairs of ids.

## Community servers

The owner can turn on **Community mode** (Settings, People & devices). Use it for a group, an organisation, or anyone you don't share a
home with. Then:

- **Nobody's password is ever kept.** "Keep my journal unlocked on this server"
  goes away, and any passwords already kept are forgotten at once. If you have a
  recovery code, the copy locked with it stays, because only your code opens it.
- **Every journal locks when it isn't used.** "Only on a restart" isn't offered.

You can see whether a server hosts a community on your phone, under your name:
if "keep my journal unlocked" says it isn't available here, it does.

## What isn't protected yet

These are real limits. If any of them matters for you, keep your own server, or
keep the entries that would hurt you most out of a shared one for now.

- **While your journal is unlocked, it's open in the program's memory** on the
  owner's computer. Someone with full control of that computer and the skill to
  inspect a running program could read it then. Locking it when you're done, and
  a short auto-lock, keep that window small.
- **Your password reaches the server.** Unlocking sends it there, over an
  encrypted connection, and the server opens your journal with it. A server
  running a modified copy of Field Notes could record it. Today you are trusting
  that the owner runs the real thing.
- **The phone app comes from the server.** Your phone loads Field Notes from the
  server each time, so a modified server could also send a modified app. This is
  why a signed app from an app store matters (below).
- **"Keep my journal unlocked on this server" puts your password in the owner's
  system keychain,** where anyone who can log in to that computer as the owner
  could reach it. Leave it off unless the server truly has to unlock itself after
  a reboot. Community servers don't offer it.
- **Some things are visible without opening anything:** your name on the server,
  how many devices you have, whether you have a recovery code, when your journal is locked or unlocked, when your
  devices were last seen, and how big your journal file is. Over time, that can
  show roughly when you use it.
- **Your phone keeps a little on itself:** entries logged while the server was
  unreachable (until the server confirms them) and the doses you have in progress,
  so combination checks still work offline. Locking your journal doesn't clear
  them. Lock your phone's screen.
- **A shared report set to disappear can still be copied.** Field Notes deletes
  it from your journal on the day, overwriting it in the file, and leaves it out
  of backups. It can't stop a screenshot, a photo, or someone copying the text
  while it's there. A journal left locked past that day keeps it, still locked
  with your password, until it's next opened.
- **Tailscale, which connects your phone to the server,** knows device names and
  when they connect, though not what they send.
- **The owner decides whether you stay.** Removing someone from a server deletes
  their journal there. Download a backup now and then.

## What would close the gap

The remaining gaps share one cause: your journal is decrypted on the server.
The fix is to decrypt it only on your own device, so the server stores and
syncs encrypted entries it can never read, and your password never leaves your
phone. Shared things (a tag, a trip report you choose to share) would then be
encrypted to the people you share them with, not to the server.

That needs a signed app installed from an app store, rather than one the server
sends, so a modified server can't swap the code that does the decrypting. It's
the next step for Field Notes, and it depends on funding the signing and the
work. Until then, this page describes the real situation.

## Before you join a server

- Use your own Tailscale account, and have the owner share just the Field Notes
  computer with you.
- Choose a long password you don't use anywhere else.
- Save your recovery code somewhere other than your phone.
- Lock your journal when you're done, or pick a short auto-lock.
- Agree as a group, up front, on who runs the server, what they can and can't
  see, and what happens when someone leaves. This page is a fair starting point
  for that conversation.
