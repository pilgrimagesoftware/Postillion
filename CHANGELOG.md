
## 0.5.0 - 2026-12-31

### <!-- 0 -->🚀 Features
- Look up dialog text through a host hook
- Document every text key and fill templates in one pass **[BREAKING]**
- Offer several issue kinds with their own label and hints
- Apply the first kind's hints from the start **[BREAKING]**
- Name screenshots in the report and reveal them after filing **[BREAKING]**
- Attach logs chosen in the dialog **[BREAKING]**
- Add host scrub rules and retry refused labels
- Retry only label refusals and scrub screenshot names first **[BREAKING]**
- Confirm before discarding a report with something entered
- Gate gpui-kit behind optional gpui feature for non-GPUI apps
- Let a report kind prefix the issue title


### <!-- 1 -->🐛 Bug Fixes
- Borrow the kind when resolving placeholders
- Filter headless screenshots, report reveal failures, harden names
- Word the browser hand-off note for logs as well as screenshots
- Size the log fence to the log and keep log paths out of the body **[BREAKING]**
- Read bounded tails of regular files and keep real paths out
- Write scrubbed copies privately, off the UI thread, browser path only **[BREAKING]**
- Open logs without blocking and read an empty tail as unreadable
- Keep the issue body and compose URL within their limits
- Keep the report when the dialog can't deliver it
- Keep the report when gh fails and nothing else takes it **[BREAKING]**
- Open Report Issue in its own window
- Keep Report in view and guard chosen content from Escape
- Restore the headed report layout and let the description grow
- Divide the report sections and outline the unfocused fields
- Apply waiting report calls before later ones


### <!-- 10 -->💼 Other
- Update gpui-kit to 0.12.0
- Bump actions/checkout from 4 to 7


### <!-- 3 -->📚 Documentation
- Match the README's ellipsis and diagnostics separators to the code
- Document kinds beside the text key table
- List the browser screenshots key in the README


### <!-- 6 -->🧪 Testing
- Cover every key's default, reveal_all and https_url
- Count reveals per test thread


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.1.1
- Merge master into develop after v0.2.0
- Merge master into develop after v0.3.0
- Merge master into develop after v0.3.1
- Keep breaking changes below 1.0.0
- Merge master into develop after v0.4.0



## 0.4.0 - 2026-12-30

### <!-- 0 -->🚀 Features
- Put gpui-kit and the `ui` module behind a `gpui` feature, on by default. Apps without GPUI can set `default-features = false` and use the rest of the crate
- Make the text keys and lookup public as `postillion::text`. The existing `postillion::ui` paths still work


### <!-- 1 -->🐛 Bug Fixes
- Keep to one report window when it is opened again before it appears, and apply the waiting prefills in order


### <!-- 10 -->💼 Other
- Update gpui-kit from 0.12.0 to 1.2.0. An app that uses the `gpui` feature has to use the same gpui-kit release, 1.2.0


### <!-- 6 -->🧪 Testing
- Count reveals per test thread


## 0.3.1 - 2026-12-08

### <!-- 1 -->🐛 Bug Fixes
- Restore the headed report layout and let the description grow
- Divide the report sections and outline the unfocused fields


## 0.3.0 - 2026-12-04

### <!-- 0 -->🚀 Features
- Add host scrub rules and retry refused labels **[BREAKING]**
- Retry only label refusals and scrub screenshot names first **[BREAKING]**
- Confirm before discarding a report with something entered


### <!-- 1 -->🐛 Bug Fixes
- Keep the report when the dialog can't deliver it **[BREAKING]**
- Open Report Issue in its own window
- Keep the report when gh fails and nothing else takes it **[BREAKING]**
- Keep Report in view and guard chosen content from Escape


### <!-- 10 -->💼 Other
- Bump actions/checkout from 4 to 7


## 0.2.0 - 2026-12-03

### <!-- 0 -->🚀 Features
- Look up dialog text through a host hook
- Document every text key and fill templates in one pass **[BREAKING]**
- Offer several issue kinds with their own label and hints
- Apply the first kind's hints from the start **[BREAKING]**
- Name screenshots in the report and reveal them after filing **[BREAKING]**
- Attach logs chosen in the dialog **[BREAKING]**


### <!-- 1 -->🐛 Bug Fixes
- Borrow the kind when resolving placeholders
- Filter headless screenshots, report reveal failures, harden names
- Word the browser hand-off note for logs as well as screenshots
- Size the log fence to the log and keep log paths out of the body **[BREAKING]**
- Read bounded tails of regular files and keep real paths out
- Write scrubbed copies privately, off the UI thread, browser path only **[BREAKING]**
- Open logs without blocking and read an empty tail as unreadable
- Keep the issue body and compose URL within their limits


### <!-- 10 -->💼 Other
- Update gpui-kit to 0.12.0


### <!-- 3 -->📚 Documentation
- Match the README's ellipsis and diagnostics separators to the code
- Document kinds beside the text key table
- List the browser screenshots key in the README


### <!-- 6 -->🧪 Testing
- Cover every key's default, reveal_all and https_url


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.1.1


## 0.1.1 - 2026-12-02

### Docs
- Security policy, code of conduct, and contributing guide

### Ci
- Dependabot for Cargo and GitHub Actions
- Manual debug workflow
- Publish to crates.io on release, with the crate description
