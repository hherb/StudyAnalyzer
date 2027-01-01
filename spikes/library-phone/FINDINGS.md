# Two apps, one paper library, on a phone (2027-01-01)

The question phase 4's iOS design turns on: can two separate apps on an iPhone
share one visible library folder, as the two Mac apps do?

**Answer.** Yes, in the phone's own storage (*On My iPhone*). Each app is
given the folder once and keeps it with an ordinary bookmark. bmlib's
`library`, unchanged, reads and writes it by path. After a restart of the
phone: **not tested yet**.

## How it was tried

Two small apps with bundle identifiers of their own (*Library A* stands for
MedicalFactChecker, *Library B* for StudyAnalyzer) on an iPhone 13 Pro Max,
signed with one team's development profile. Neither has an App Group. All file
work is bmlib `7212a9cb`; the paper is `real_rct.xml` (92,021 bytes).

| Step | Result |
|---|---|
| A is given *On My iPhone* and saves the paper | saved in a folder A made there |
| B is given the folder A made | finds the paper, reads it, digest right |
| B saves the same paper | no second file; the record shows both apps |
| A is installed again over itself (an app update), then opened | still reads the library |
| B is closed, then opened by a `libraryspikeb://open?pmid=…` link (sent from the Mac) | reads the library and finds the paper |
| A's button opens B by that link | B opens at once, no question asked |
| The phone is restarted | **not run** |

A step takes 5 to 83 ms with one paper in the library.

## What the design must allow for

- **The folder picker offered no way to make a folder.** The app has to make
  the library's folder itself, inside the one picked. *On My iPhone* itself can
  be picked.
- **A folder in use is refused** by bmlib's rule (a library never mixes with
  the user's files). *Downloads* was the first pick, and it held a file.
- **Two people, or one on two days, pick different levels**: A had the parent,
  B the library folder itself. Both must lead to the same library.
- The bookmark is made with no options; `.withSecurityScope` is the Mac's.
- bmlib's reads and writes were not coordinated (`NSFileCoordinator`), and
  nothing went wrong with one app in front at a time.

## Not tried

A restart; iCloud Drive or another provider; many papers; both apps writing at
once; an iPad; a folder inside an app's own area; deleting and reinstalling an
app.

## Running it again

`phone.sh` says what it needs: `DEVICE`, `TEAM` and `PROFILE` as for
`../embedder-phone/phone.sh`, then `./phone.sh install`, `launch a|b`,
`log a|b` and `remove`. `cargo test` checks the shared part on a Mac.
