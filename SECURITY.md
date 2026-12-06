# Security policy

## Reporting a vulnerability

Please report security problems privately through GitHub: open the
repository's **Security** tab and choose **Report a vulnerability**. Don't
open a public issue for them.

Include what you found, how to reproduce it, and which form of Glimmer it
affects (web server, desktop app or Android app). You'll get a reply within a
week.

## Scope

Glimmer is meant for a trusted home network. The web server has no login by
design: anyone who can reach its port can control the lights, as the README
explains. The WiZ protocol has no authentication either, so a device on your
network can pretend to be a bulb or talk to the bulbs directly. Reports that
only restate these aren't vulnerabilities, but these are in scope:

- a website you visit being able to control your lights through Glimmer
- reading or changing files outside Glimmer's own state file
- crashing the server or app with a packet from the network
- anything that lets a bulb's reply run code or inject content into the UI

## Supported versions

Only the latest release gets fixes.
