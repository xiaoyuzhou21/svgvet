# Security Policy

svgvet is a report-only scanner for SVG files. It never modifies, cleans or
executes the files it checks, and it never fetches external references.

## What svgvet is not

svgvet is **not a sanitizer** and a clean report is **not a guarantee** that
an SVG is safe. It is a rough scanner, not a parser-grade security boundary.
To clean an untrusted SVG use a real sanitizer such as DOMPurify or
svg-hush, serve untrusted SVG with a restrictive `Content-Security-Policy`
and/or `Content-Disposition`, and do not inline untrusted SVG into HTML
without sanitizing.

## Reporting a vulnerability

If you find an SVG payload that svgvet passes but that executes script or
loads external resources in a current browser, or a bug in svgvet itself
(crash, hang, excessive memory on a crafted file), please report it
privately to the maintainer (Alejandro) via GitHub Security Advisories on
the repository once it is public, rather than opening a public issue with a
live payload. Include the smallest SVG that reproduces the miss and the
browser/renderer where it triggers.

## Supported versions

Only the latest release is supported. This project is a local prototype
(0.1.0) and has not been published yet.
