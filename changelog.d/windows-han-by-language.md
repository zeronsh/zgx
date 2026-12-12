---
section: fixed
---
- **On Windows, Han characters fall back to their text's language's font, as in Chrome** (zgx-text): a Japanese text's kanji take the Japanese family its kana take (Yu Gothic, Meiryo), a Korean text's take Malgun Gothic, and a traditional Chinese text's take Microsoft JhengHei. Chrome picks Han's family by the content's language (`LayoutLocale::LocaleForHan`). Before, every kanji took simplified Chinese's Microsoft YaHei, heavier beside the kana. The language is the text's own (`lang`), or else what its line's kana or hangul say. macOS's fallback, Core Text's, picks Han's face itself and is unchanged.
