---
type: Gotcha
title: Bundled license folders on case-sensitive file systems
description: "Why a build on Linux may miss a crate's license files that the Windows package picks up, and how to compare the notices."
tags: []
status: stable
generated: { by: codex/gpt-6.3-astra, at: 2026-12-20T13:31:50Z }
touches: [packaging/third_party_licenses.py, packaging/test_third_party_licenses.py]
asks:
  - Why does the Linux package say enum-map has no license file?
  - How do I compare the Windows notices against a local cross-target build?
  - Which license folders should the package generator read?
fingerprint: v3-51e1500b5f3a0048.0383e04b21981268/3451b05878c2d9e1/0567b2c627d5c235.e349e0d452e99a26/fac4b09a317d98a3/3bc8a1a58fa58717
created: 2026-12-20
author: august
---
The first Viewer 0.11.0 trial installer included Apache-2.0.txt, MIT.txt and CC0-1.0.txt for both enum-map 3.1.0 and enum-map-derive 1.0.1. The same Windows target checked on Linux produced two missing-file notices. Both crates use an uppercase LICENSES directory. Joining the lowercase name worked only where the file system ignored case.

Match the actual directory entries by lowercase name, keep the original path for reading, and sort the file names as strings. Sorting Path objects changes the order of mixed-case file names on Windows. Keep the icons folder restricted to license names so a plain catalog stays out. The test in packaging/test_third_party_licenses.py exercises all three rules.

Compare the generated notices for the same target and include the same DXC files for Windows. Different targets link different dependencies.
