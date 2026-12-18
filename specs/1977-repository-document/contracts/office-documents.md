# Contract: Office and OpenDocument files are documents

`archive::documents::is_document(path) -> bool` is called by `archive::detect::classify` when `kind` is `ArchiveKind::Zip`. A document is not an archive candidate (`classify` returns `None`). A zip that `zip::ZipArchive` cannot open stays `Zip`, as today.

| Kind | Rule |
|---|---|
| Office Open XML | the central directory names `[Content_Types].xml` and at least one of `word/document.xml`, `xl/workbook.xml`, `ppt/presentation.xml` |
| OpenDocument | entry 0 is `mimetype`, stored (no compression), and its first bytes are `application/vnd.oasis.opendocument.` (at most 80 bytes are read) |

**Not documents:**
- NuGet packages (`[Content_Types].xml` with none of the main parts);
- EPUB books (`mimetype` `application/epub+zip`);
- jars, wheels and every other zip.

**Effect:** no component, no C252 entry, no composition change. The file tier lists archives by extension, and Office extensions are not in its list, so a document is not listed by any tier.
