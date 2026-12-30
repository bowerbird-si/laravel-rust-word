# Word document behaviour for Rust and Go

This is the contract for an independent implementation of `phpoffice/phpword` 1.4.0
(6d75328229bc93790b37e93741adf70646cea958, LGPL-3.0-only). It covers both
`laravel-rust-word` and `laravel-go-word`. The framework-free library owns the document model,
conversion and codecs. The Laravel layer can bind scoped defaults, an asset resolver and a response
writer. No process-wide mutable document state should be necessary.

Work from this document, the standards, published user documentation and the case/fixture pairs.
Do not inspect the reference code, its tests, installed dependencies or `conformance/php`.
The [case contract](../conformance/README.md) defines observations. [The inventory](../parity.toml)
is the checklist. A planned row still needs native code and failing-then-passing tests in each language.
A fixture establishes a particular result, never permission to copy a support file or ship a generated template.

## References and interpretation

* [ECMA-376 / ISO/IEC 29500](https://ecma-international.org/publications-and-standards/standards/ecma-376/),
  Part 1 chapters 11 and 17 (WordprocessingML), 20–21 (DrawingML and charts), 22 (shared types,
  Office Math and properties), Part 2 (Open Packaging Conventions), Part 3 (markup compatibility)
  and Part 4 (transitional vocabulary including VML). Use the transitional namespace family.
* [OpenDocument 1.2 schema](https://docs.oasis-open.org/office/v1.2/os/OpenDocument-v1.2-os-part1.html)
  chapters 3–6, 9–10, 14–16 and [packages](https://docs.oasis-open.org/office/v1.2/os/OpenDocument-v1.2-os-part3.html).
  Use presentation [MathML](https://www.w3.org/TR/MathML3/chapter3.html).
* Microsoft Rich Text Format Specification 1.9.1, especially destinations, character sets, Unicode,
  section formatting, tables and pictures. For binary files use Microsoft [MS-CFB](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-cfb/)
  and [MS-DOC](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-doc/), including the
  [piece table example](https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-doc/a30a9a42-cf78-4974-b99f-d559639ee383).
* [HTML](https://html.spec.whatwg.org/multipage/), [CSS 2.2](https://www.w3.org/TR/CSS22/),
  [XML 1.0](https://www.w3.org/TR/xml/) and [XSLT 1.0](https://www.w3.org/TR/xslt-10/).
  HTML import accepts an XML-shaped subset.

Names below identify public options and standard elements. Omitted values mean absent/inherited
unless a default is given. Preserve the difference between absent, false, zero and empty text.
Style maps apply in supplied order. Ignore unknown style keys and accept a leading underscore on a key.
Numeric options accept finite numbers and numeric strings. Integer setters truncate toward zero.
Ordinary invalid numbers/booleans preserve the previous setting or its default. Booleans require
true or false. Closed enums reject a nonblank unknown spelling with an invalid-argument error,
blank selects the fallback. Exceptions are specified below. Use typed errors identifying the operation,
option and part. Preserve I/O causes. The reference's exception categories and post-write invalid
documents are distinguished in the case contract. Reject impossible native representations.

## Document, collections and files

The legacy createSection and document-properties accessors are aliases of section creation
and document information access. A new document has no sections. It owns properties, settings, compatibility, media, styles and ordered
collections of titles, bookmarks, notes of each kind, comments and charts. Starting a PHP document
clears shared styles/media and unsets default RTL. Isolate these per document. Append sections with
optional page style, expose ordered lookup and caller-defined sorting. Section IDs start at one.
Get section or child by zero-based key, missing gives no value. Appending returns the child with
its parent, part, one-based insertion index and opaque identity. Remove by key or identity. Missing
is a no-op and surviving keys stay put. Count live elements. Collections support iteration, count,
zero-based get, append returning index and replacement of an existing slot only. Register notes, links,
media and references with the owning document. Distinguish repeated uses from distinct assets,
deduplicate the same source and media kind within a part, enumerate by part and optionally kind,
allow reset. Relationship identifiers are local to the source part.

A section, header, footer, cell or text box accepts a paragraph run, plain or rich list item and table.
A section, header, footer or cell accepts a text box or preserved field text. Titles go in a section,
header or cell. Charts go in a section or cell. Only a section accepts TOC and page break.
Check boxes go in a section, header, footer, cell or text run. Footnotes and endnotes go in a
section or its cells or text runs. A list item run also accepts a footnote and a text run.
Top-level containers, runs, list runs, notes and change spans accept text, links, bookmarks, breaks,
images, objects, fields, lines, shapes, forms and structured controls. Notes are inline containers.
Provide ruby and formula insertion wherever their inline representation is legal. Reject invalid
placements such as a table in a run with a container error. PHP silently ignores unknown dynamic
add methods. A typed API can make them unavailable.

Select `Word2007` by default for load and save. Other names are `ODText`, `RTF` and `HTML`.
`MsDoc` is read only. Unknown names fail at selection. File readability alone does not establish a
valid format. Support path, byte buffer or stream and delivery as an attachment with the matching
media type and filename. Document save returns true on success and propagates writer errors. Direct writers
report write/open failures. The attachment media types in format order Word2007, ODText,
RTF and HTML are application/vnd.openxmlformats-officedocument.wordprocessingml.document,
application/vnd.oasis.opendocument.text, application/rtf and text/html. The attachment uses
binary transfer and requests revalidation. Expose memory output for HTML and RTF. Writers can change document,
temporary directory and disk cache (off by default, requested directory must exist). Loading uses
readDataOnly and imageLoading both true by default. The former does not guarantee unstyled text.
The latter controls Word image materialization. A missing/unreadable file fails before parsing.

An explicit configuration filename selects only that file. Otherwise PHP tries phpword.ini
then phpword.ini.dist. Missing or unparseable input returns an empty map. Apply recognized
setting names and return their supplied values, ignoring unknown keys. Expose a platform
temp directory by default,
XML compatibility (true, compact output), ZIP backend (ZipArchive by default, PclZip alternative),
and PDF renderer name/path/options. Unrecognized backend or renderer and nonexistent renderer
directory fail selection. PHP supports DomPDF, TCPDF and MPDF. PDF is delegated to a separate
renderer with HTML as input. Supply HTML for caller rendering. No PDF engine is required.
Output escaping defaults off in PHP. True converts literal text to escaped XML/HTML or RTF,
including template values. Off expects pre-escaped content and can yield malformed output.
Keep explicit trusted markup separate from ordinary value insertion. See the [threat model](threat-model.md).

## Units and defaults

The conversion helpers use 1 inch = 2.54 cm = 72 points = 6 picas = 1,440 twips = 96 px =
914,400 EMU. Default operand is one. Preserve fractions except conversions to EMU, EMU to px and
both angle directions, which round to nearest with halves away from zero. One degree is 60,000
angle units. CSS accepts zero, decimal lengths with a leading digit and lowercase px, pt, pc, mm,
cm or in. PHP drops an optional sign. Literal pt returns its numeric substring. Other unitless values,
whitespace, relative units, uppercase suffixes and malformed input give null in cssToPoint and
zero in the derived converters. Do not silently use the CSS helper for general signed lengths.

Measurement unit defaults to twip. The alternatives cm, mm, inch, point and pica scale selected
Word distances by 567, 56.7, 1440, 20 and 240 respectively. Section margins, header/footer/gutter
and column gap equal to their built-in defaults stay in twips. Explicit page dimensions, font points,
chart EMU and image pixels retain their own units. Invalid unit leaves the old one.
Western and Asian fonts start at Arial, 10 pt, black (000000), script hint default, paper A4.
Setting empty/whitespace names, colour or paper fails and retains the old value. Global font size
requires a number whose integer part is positive. Default RTL is tri-state (inherited/true/false).

Named colour conversion recognizes Word highlights. Use the CSS RGB values for matching names,
except green is light green, cyan and magenta are saturated, darkYellow is 8B8B00 and darkGray
is A9A9A9. Unknown strings pass through. HTML colour conversion strips one initial # or resolves a
name, expands three digits by repeating each, accepts six digits, returns three byte values and
treats a nonhex pair as zero. Other lengths give false. The conversion fixtures show casing.

## Page layout and running content

Each section starts portrait. A3, A4, A5 and B5 use ISO metric sizes. Letter, Legal and Folio are
8.5 inches wide by 11, 14 and 13 inches. Setting paperSize resets dimensions. pageSizeW and
pageSizeH override dimensions in twips. Applying orientation orders the current sides with the
long edge horizontal for landscape or vertical for portrait. PHP can emit fractional twips. Use
nearest integer page dimensions in `w:pgSz` (A4 11906 × 16838) and compare at this precision.
Each marginTop/Right/Bottom/Left is 1440. gutter adds binding space (0). headerHeight and
footerHeight are distances from edges (720). Write these in `w:pgMar`. Page borders use the
edge options below, offset from page. colsNum and colsSpace set equal columns (1, gap 720).
breakType selects nextPage, continuous, nextColumn, evenPage or oddPage. No value omits
`w:type`. vAlign permits top, center, both and bottom. pageNumberingStart restarts page numbering,
otherwise continue. Optional lineNumbering selects start and increment (both 1), distance from text
and restart continuous, newPage or newSection. The public line start is one-based. Subtract one for the Word start attribute.

Each header/footer is an independent ordered container with type default (odd pages), even or first.
The literal type odd is rejected, as in headers-headerodd and headers-footerodd.
Reject other types. Indices start at one in each collection. Add first to either side to request
`w:titlePg`. Enable evenAndOddHeaders for distinct even-page content. Reference actual parts
from section properties. Omitted references inherit per Word rules. Put each nonfinal `w:sectPr`
in the terminating paragraph properties and the final one directly under `w:body`.
A page break uses a paragraph containing `w:br` of type page. A text break repeats count times
(default one, nonpositive gives none), as an empty paragraph with optional styles outside runs
and a line break inside. Preserve leading/trailing whitespace, tabs, non-ASCII and empty strings.
Do not split ordinary text on a newline as template substitution does.

## Runs and styles

A standalone text insertion takes text, font, paragraph style, in that order. It creates a paragraph.
A text run takes a paragraph style and groups ordered inline children in one paragraph. Ignore
child paragraph formatting inside a run. Strings in style positions reference registered names.
Maps are direct formatting. Register font (optionally with paragraph), link, paragraph, title,
table (optional first row) and numbering styles. The first registration of a name wins even across
kinds. Look up by name, count, enumerate in registration order and reset. Indices start at one.
Default paragraph style defines Normal. Named paragraphs inherit via basedOn (Normal), next
chooses the following style. Direct formatting overrides the named style. Keep an explicit false
when it cancels a character property. Automatic styles may be marked and indexed.

| Run option | Observable formatting |
| --- | --- |
| name, hint | Set ascii, hAnsi, eastAsia and cs faces together. Hint selects default, eastAsia or cs. |
| size, color | Point size becomes twice the value in sz and szCs. Use six hex digits, no prefix, for RGB. PHP accepts free colour strings. |
| bold, italic | Emit regular and complex script variants. |
| underline | Omitted or empty means none. Single, words, double, dotted, dash and wave families use Word underline values. PHP passes arbitrary nonempty spellings through. |
| superScript, subScript | Mutually exclusive vertical alignments. Setting one true clears the other. |
| strikethrough, doubleStrikethrough, smallCaps, allCaps | Each pair is exclusive. Setting one true clears the other. |
| fgColor, bgColor, shading | Named highlight, background fill, or a full shading record respectively. |
| scale, spacing, kerning, position | Horizontal percent, tracking in twips, kerning threshold in points written doubled, signed baseline displacement in half points. |
| hidden, noProof, rtl | Vanish, skip spelling/grammar and select complex-script direction. |
| lang | A Latin locale or a record with Latin, East Asian and bidirectional locales. RTL can reuse Latin as bidi. |
| whiteSpace, fallbackFont | Override HTML white-space and generic fallback family. Both default empty. |
| lineHeight | Apply the line multiplier to the associated paragraph. letter-spacing aliases spacing and line-height aliases lineHeight. |

Language strings replace underscores with hyphens. Two letters expand to lower-case language
and upper-case same letters as region. und becomes en-EN. zxx is allowed. Other nonnull strings
without a hyphen fail. Numeric language IDs represent Windows locales. Use the public locale
registry for mappings. Paragraph bidi sets `w:bidi` independently of run RTL.

Paragraph alignment supports start/end, left/right, center, both, justify, distribute, numTab,
three Kashida strengths and thaiDistribute. Unknown alignment is ignored. textAlignment sets
vertical alignment of glyphs (auto, top, center, baseline, bottom). indentation has left, right,
firstLine and hanging in twips plus firstLineChars in hundredths of a character, all initially zero.
Direct indentLeft/Right/FirstLine/FirstLineChars/Hanging target the same fields. Style-map
indent and hanging use half-inch multiples. A tab has position 0 by default, type clear, left,
center, right, decimal, bar or num and leader none, dot, hyphen, underscore, heavy or middleDot.
Keep tab stops in input order.

spaceBefore and spaceAfter give paragraph gaps. spacing (also line-spacing) is extra line space.
The space record groups before, after, line and lineRule. With auto rule add 240 to line when
writing it. With exact or atLeast write the supplied distance. lineHeight is a multiplier of 240
in auto mode. PHP strips nonnumeric framing from strings and rejects zero/unparseable multipliers
as invalid style. widowControl starts true. keepNext joins the next paragraph, keepLines avoids
a split, pageBreakBefore starts a page, contextualSpacing suppresses gaps between like styles,
suppressAutoHyphens disables automatic splitting. All five start false. Borders and shading use
the same edge and fill vocabulary as cells. numStyle and numLevel (0) attach numbering.

## Headings and lists

Title takes string or rich run, depth (1) and optional known page. Zero uses Title and is excluded
from automatic bookmarks. Other depths use registered Heading_N with serialized style HeadingN,
and a paired bookmark named _Toc followed by the title relation number. Register heading styles before adding titles. An unregistered style
does not create formatting. A TOC takes font/style, layout, minimum (1) and maximum (9, zero
uncapped). Collect titles including later additions in document order within that inclusive range.
Use a TOC field with outline range and switches h, z and u. Each entry links to its title, uses
(depth minus one) × indent (200) twips, a right tab at tabPos (9062) with tabLeader dot and a
PAGEREF field with h. A supplied page is the cached result. No pagination engine is implied.

ListItem takes text, depth (0), font, list style and paragraph. ListItemRun takes depth, list style
and paragraph and accepts inline content. A named list references an instance. Legacy listType
1 selects square, 3 filled bullet (default), 5 open bullet, 7 decimal, 8 nested decimal and 9
alternating alphanumeric. Derive glyphs from the desired appearance. Do not import a numbering
preset file. Named schemes accept singleLevel, multilevel or hybridMultilevel. A numbering
instance links a numId to an abstract definition. Ordered levels supply level (zero-based),
start (1), format (ST_NumberFormat), restart trigger, pStyle, suffix (tab, space or nothing),
text with %1 through %9 substitutions, alignment, left, hanging, tabPos in twips, font and hint.
A bullet uses literal text. Keep the same instance across intervening paragraphs. A new
instance restarts. Serialize `w:numPr` with ilvl and numId and resolve both definitions.

## Tables, rows and cells

Add rows to a named or inline table, then cells to a row (or to the table's latest row).
Expose ordered rows, cells and styles. The column count is the largest physical cell count.
Use the widths of the first row reaching that maximum for `w:tblGrid` and ODT table columns.
The table-level columnWidths setting has no effect. Do not count extra columns for gridSpan in that query. Adding a cell without an existing row is invalid. Keep a paragraph at the
end of each cell, also after nested tables. An empty table has no data rows.

| Scope | Options and meaning |
| --- | --- |
| Table | width 0, unit auto. dxa means twips, pct means fiftieths of a percent, nil suppresses width. A width override on a named table is pct. layout autofit or fixed. alignment start, center or end. bidiVisual reverses visual column order. |
| Table spacing | cellSpacing leaves space between cells. cellMargin sets all inner offsets and cellMarginTop/Right/Bottom/Left override each. indent is a value/unit pair defaulting to 0 dxa. |
| Floating table | position sets leftFromText, rightFromText, topFromText, bottomFromText and horzAnchor/vertAnchor (margin, page or text), numeric tblpX/Y or relative tblpXSpec/YSpec (horizontal left/center/right or vertical top/center/bottom, also inside/outside). Absent means inline. |
| Row | Optional height is a minimum unless exactHeight. tblHeader repeats the row, cantSplit prevents a page split. All three flags default false. |
| Cell | Optional width in dxa, unit as above. vAlign follows section choices. textDirection uses ST_TextDirection (lrTb, tbRl, btLr and vertical variants). noWrap defaults true. paddingTop/Right/Bottom/Left override table insets. |
| Merge | gridSpan gives horizontal column count. vMerge restart opens a vertical group, continue extends it in each following row at the same grid position. Supply continuation cells explicitly. |

borderSize, borderColor and borderStyle set the four edges, with Top, Right, Bottom or Left
inserted after border for individual edges. Size is eighths of a point. Use single and black
for a visible edge without explicit style or colour. Table borders include InsideH and InsideV
size and colour. Missing sizes do not imply visible rules. bgColor is a fill shortcut. shading
selects pattern (clear by default, solid, horzStripe, vertStripe, diagStripe, horzCross or
diagCross), foreground color and background fill. Named first-row overrides belong in
`w:tblStylePr` of type firstRow. This is separate from row repetition.

## References, review and fields

Bookmarks pair start/end with a shared ID and name at the target. Link arguments are target,
display text (omitted or null defaults to target, an explicit empty string stays empty), font, paragraph and internal flag (false). External links
use part-local hyperlink relationships, internal links use `w:anchor` without a relationship.
Keep the display content separate from the destination. Do not follow links during conversion.

A note takes an optional paragraph style and creates a reference in the parent and a separately editable story. Emit matching IDs
in footnotes or endnotes, keeping separators distinct. Footnote properties are section-local.
pos chooses pageBottom, beneathText, sectEnd or docEnd, numFmt selects a Word numbering
format, numStart sets the first label, numRestart selects continuous, eachSect or eachPage.
Absent settings leave numbering to the application. Comments take author, optional date and
initials, and comment content. Register each once. Attach start and end to existing elements,
including the same element for a one-element range. Emit matching range markers and a reference
to the comment story. Reject comments on comments. Change information consists of INSERTED
or DELETED, author and optional date. Represent insertions with `w:ins`, deletions with
`w:del` and `w:delText`. Keep markup even if the viewer hides changes.

PreserveText splits literal text and braced instructions such as {PAGE}. Emit each instruction
without its braces between begin and separate field characters, then end. Never calculate fields.
A typed Field accepts type, property map, ordered options, optional text or run and optional font.
Reject unknown type, property key or non-string/non-run text. PHP checks option positions against
the allowed list length and accepts backslash-prefixed keys. It does not consistently validate
the values themselves. Ordinary fields quote supplied string text before properties, emit a
separate character and cache the text or 1 as an unproofed result. Rich arguments preserve runs.
Instructions have spaces between tokens. Use the field fixtures for the surrounding spaces.

| Instruction | Arguments and switches |
| --- | --- |
| PAGE, NUMPAGES | format uses \* (Arabic, roman, alphabetic and Word variants). NUMPAGES also accepts numformat via \#. PreserveFormat adds \* MERGEFORMAT. |
| DATE | dateformat uses \@ and a quoted pattern. PreserveFormat as above. LunarCalendar, SakaEraCalendar and LastUsedFormat add \h, \s and \l. |
| MACROBUTTON | macroname then label, unevaluated. |
| XE, INDEX | XE quotes an entry with optional Bold and Italic (\b, \i). INDEX permits PreserveFormat. |
| STYLEREF, FILENAME | Quoted StyleIdentifier or filename case format (Upper, Lower, FirstCap, Caps). Both permit PreserveFormat. Path adds \p for filenames. |
| REF | Unquoted bookmark name. Word switches f, h, n, p, r, t, w select note mark, hyperlink, paragraph number, relative position, relative context, trimmed numbering and full context. |

CheckBox takes name, adjacent label and optional font/paragraph. Legacy FormField defaults to
textinput. It stores name, default, current value and ordered entries. Use `w:ffData` enabled,
calculation on exit off, and FORMTEXT, FORMCHECKBOX or FORMDROPDOWN. For checkbox write
automatic size and boolean default/checked. For dropdown use zero-based entry indices and
listEntry text. An absent value falls back to default. PHP may treat false or zero as absent too. Structured controls (SDT) use `w:sdtPr`
with lock sdtLocked, unique ID, optional alias for display and tag for machine lookup. Types are
plainText, comboBox (fallback), dropDownList and date. List items map stored keys to labels.
Write value in `w:sdtContent`. Date uses Gregorian dateTime, en-US and d/M/yyyy.

## Media and drawings

Accept a trusted path, bytes or an explicitly resolved source. Sniff dimensions and type before
insertion. JPEG, GIF and PNG are common to all sources, local files additionally allow BMP and
TIFF. Invalid content gives an image error, recognized unsupported formats a type error.
Expose original source and kind, MIME, extension, generated media name/index, optional display
name, dimensions and binary or base64 content. Neither dimension means use pixel counts, one
means scale the missing side proportionally, both specify the box even if distorted. The VML
writer labels default image dimensions in points. A header watermark is an image marked to
float behind text. Embed the image in the owning part with a relationship, including headers.
The legacy Object alias and OLEObject accept existing doc, xls, ppt, docx, xlsx or pptx files,
reject others and embed bytes with a separate preview image. Use an original or caller-supplied
preview. Never reuse the PHP icons.

Frame dimensions width/height and left/top offsets (0) take pt by default or px. alignment places
the containing paragraph. pos selects absolute or relative placement. hPos supports left, center,
right, inside and outside, vPos substitutes top and bottom for left and right. hPosRelTo and
vPosRelTo support page, margin and corresponding margin areas, also column/char horizontally
and text/line vertically. Images default to left relative to character and top relative to line.
wrap is inline for images, or square, tight, through, topAndBottom, behind or infront. Set
wrapDistanceTop/Right/Bottom/Left to clear surrounding text. position is numeric stacking
order. Legacy image marginLeft/Top, wrappingStyle, positioning, posHorizontal/Vertical and
posHorizontalRel/VerticalRel express those same options.

* A line has frame, straight connector, flip (false), weight, color, optional beginArrow/endArrow
  (block, open, classic, diamond or oval), dash (dash, rounddot, squaredot, dashdot, longdash,
  longdashdot or longdashdotdot). A text box has frame, borderSize/Color, bgColor, innerMargin
  or individual sides and an ordered block story inside `w:txbxContent`.
* Shape type is arc, curve, line, polyline, rect or oval. Space-separated points give start/end
  angles for arc, coordinate pairs for line, then two controls for curve, or every vertex for
  polyline. roundness changes a rectangle's corners. Optional frame, fill color, shadow color
  and offset, extrusion (parallel or perspective, color) and outline map to VML. Outline includes
  weight, color, dash, line (single, thinThin, thinThick, thickThin or thickBetweenThin), endCap
  (flat, square, round) and startArrow/endArrow, including none. Unset effects are absent.
* Charts take type, parallel categories and values, optional style and series name. Append series
  in order using the same triples. Preserve point order, zero and negative values. Write a
  `w:drawing` inline frame linked to a chart part, literal category and numeric value data and
  named series in `c:plotArea`. Pie is the fallback. Doughnut has a 75 percent hole. bar and
  column select horizontal and vertical bars, with stacked_ and percent_stacked_ variants.
  Other types are line, area, radar (standard) and scatter (marker). Axis charts need paired
  cross-references. 3d defaults off and does not apply to doughnut, radar or scatter.
  Width and height are 1,000,000 EMU each. title, categoryAxisTitle, valueAxisTitle and colors
  are unset. showLegend defaults false, legendPosition r (also b, t, l, tr). showGridX,
  showGridY and showAxisLabels start false. categoryLabelPosition and valueLabelPosition are
  nextTo, low or high (first is default). majorTickPosition is none, in, out or cross.
  dataLabelOptions initially enables showVal and showCatName. showLegendKey, showSerName,
  showPercent, showLeaderLines and showBubbleSize are false. Partial settings retain defaults.
* A formula is an ordered math expression. Support rows of identifiers, operators, numbers,
  fractions with numerator/denominator and superscripts with base/exponent. Word uses `m:oMath`,
  `m:r`, `m:t`, `m:f` with `m:num`/`m:den` and `m:sSup`. ODT uses MathML with mi, mo, mn,
  mrow, mfrac and msup. The reference dependency is phpoffice/math 0.3.0
  (fc31c8f57a7a81f962cbf389fd89f4d9d06fc99a). Its Word writer rejects the superscript fixture.
  Return an unsupported-expression error there unless a separately reviewed extension is added.
* Ruby takes a base run and annotation run. Emit properties, annotation, then base in `w:ruby`.
  Alignment defaults distributeSpace, also center, distributeLetter, left, right or rightVertical.
  fontFaceSize 12, fontPointsAboveBaseText 22 and fontSizeForBaseText 24 set hps, hpsRaise
  and hpsBaseText. languageId defaults ja-JP. Preserve the two texts separately across formats.

## Metadata and settings

Core properties creator, lastModifiedBy, title, description, subject, keywords and category
start empty, as do extended company/manager. created and modified default to now, accept Unix
timestamps and serialize in UTC. Setting lastModifiedBy to null uses creator. Custom properties
are keyed by name with existence, enumeration, type and value lookup. Infer boolean, integer,
float and string or specify b, i, f, s, d for date and u for unknown. Use typed variant values
in custom properties with unique property IDs. Dates convert between timestamp and filetime.

Write the following in `word/settings.xml`. Booleans default off unless noted. Omitted tri-state
options inherit application defaults. Compatibility mode is 12 unless changed, null omits it.
zoom is 100 percent or a named none, fullPage, bestFit or textFit. mirrorMargins alternates inner
and outer margins. bookFoldPrinting requests booklet imposition. themeFontLang holds Latin,
East Asian and bidi locales. decimalSymbol is a period. updateFields requests recalculation on
open. evenAndOddHeaders activates even stories. proofState accepts spelling and grammar clean
or dirty. hideSpellingErrors and hideGrammaticalErrors suppress marks. autoHyphenation enables
automatic breaks, consecutiveHyphenLimit caps adjacent hyphenated lines, hyphenationZone sets
the permitted gap (writer default 425), doNotHyphenateCaps excludes capitals. trackRevisions
records edits. doNotTrackMoves and doNotTrackFormatting exclude those edit types. revisionView
selects markup, comments, insDel, formatting and inkAnnotations independently.

Proofing and revision options are independent of text already marked with revisions.
No protection by default. Editing modes none, readOnly, comments, trackedChanges and forms
set enforcement. With a password, use the standard Word editing-protection verifier via an
interoperable library, SHA-1 by default, spinCount 100000, optional 16-byte salt (reject other
lengths), algorithm ID and base64 salt/hash. Without a password omit verifier attributes.
Editing restrictions do not encrypt the file.

## Template operations

Use a private working copy of the input DOCX. Discover the main part from the content type,
including alternate document names, and open the settings, relationships and numbered headers
and footers. Retain all untouched entries. Expose a temporary path and package view for trusted
edits. save closes the archive and returns the temporary path. saveAs writes a separate chosen
destination. Copy, temporary file, invalid ZIP and finalization failures must be distinguishable.
Replacing a field does not cause Word to evaluate it. setUpdateFields defaults true when called,
sets or adds the settings flag, and false explicitly disables it.

### Names, counts and values

* The default opening characters are a dollar sign followed by a left brace, the closing character
  a right brace. Opening and closing sequences may be set together or independently. Accept
  a bare name or a complete macro for ordinary replacement. Match literal case-sensitive names,
  including spaces. Discover nonoverlapping occurrences to the next closer within one line.
  Return counts keyed by the exact inner string including image arguments, block markers and
  indices. Unique names keep first occurrence, main story first, then headers, then footers.
  The main text can contain repeated adjacent tokens. Missing names leave content unchanged.
* PHP joins default macros split by markup on load, including an opening split between runs.
  Preserve surrounding text and the formatting of the first fragment. Custom delimiters assigned
  after load do not retroactively repair split tokens. Discovery operates on serialized XML, so
  escaped angle brackets do not match literal angle delimiters. Prefer plain punctuation.
* setValue accepts a name and a value, parallel arrays, or an array of names with one common
  value. An exhausted replacement array supplies empty text. setValues takes an ordered map.
  Substitutions are sequential. A later name can match earlier replacement text. The default
  limit −1 means all, 0 none, positive N at most N per name per part. Text is UTF-8. Escape
  when enabled and convert CRLF, standalone CR and LF to one `w:br` each between text nodes.
  Keep a literal dollar sign and backslash in ordinary unlimited replacements. With a finite
  limit PHP uses regular-expression replacement semantics. Numeric dollar and backslash
  references expand matching groups, including the full match at index zero.
* Reader variable extraction is a separate operation. Load the file, concatenate direct Text
  children of top-level TextRun elements within each section, match default tokens with nonempty
  contents, trim the names and preserve duplicates. It does not scan headers and cells.

### Rich replacements

Inline complex value replaces the first containing run in the main story. Split prefix and suffix
into runs with the original properties. Write the new element as inline content. A complex block
instead replaces the whole containing paragraph including nearby text. replaceXmlBlock uses
the requested ancestor (paragraph by default) and trusted XML. Missing ancestors give no change.
setCheckbox looks for a containing `w:sdt`, sets `w14:checked` to 1 or 0 and the visible symbol
to ☒ or ☐. A plain text placeholder is insufficient. setChart adds a chart part, content-type
override and relationship, then replaces the paragraph with a drawing. Use a fresh part name
and relation ID. Preserve unrelated relationships. Apply a trusted XSLT stylesheet to the main
story and headers/footers with optional parameters and parameter namespace. Report stylesheet,
parameter, XML parse and transform errors separately.

setImageValue accepts one or several bare names and paths, option records or deferred suppliers.
Evaluate only matching names. Match exactly or before a colon. Pair arrays by position, using
the first image as fallback. Process body, headers and footers. Split surrounding text on each
side of the inserted picture. Maintain media type registration and part-local image relationships.
An unreadable or unsupported source fails. A limit applies to replacement of matched XML text
and PHP may stop iterating candidate names early. For predictable selective edits put one token
in each run.

| Image argument | Meaning |
| --- | --- |
| width:height:ratio | Positional fields after the name. Empty dimensions request proportional calculation. |
| 60x40 or size=60x40 | Width and height pair. Named width=, height= and ratio= also work. |
| Option record | path is required. Explicit width, height or ratio wins over its inline counterpart. |
| Dimensions | Numbers mean px. Also accept cm, mm, in, pt, pc, px, %, em, ex or auto. Missing or invalid dimensions fall back individually to 115px and 70px. |

Preserve aspect by default. With matching units fit inside the box without cropping, reducing
one side. Leave unmatched units and auto alone. With one empty side infer it in the other unit,
with both empty use native pixel dimensions. False, empty, a dash, f and false as a word disable
fitting when supplied as the ratio argument. In the compact width-by-height form use ratio=
explicitly. A second positional argument is still height.

### Repetition

Block markers are separate paragraphs named for the block and slash followed by its name.
Use well-paired, distinct markers. PHP matches serialized markup greedily, so overlapping or
repeated same-name boundaries have no nesting guarantee. cloneBlock returns the interior XML,
or no value if absent. Defaults are one copy, replace true, indexVariables false, no replacement
maps. With replace false return the interior without changing the document. Otherwise drop both
marker paragraphs and insert the copies in order. Nonpositive counts produce no copies.
Indexing appends #1, #2 and so on before the first colon of every macro, including image macros.
It takes precedence over replacement maps. With maps, produce one copy per map regardless of
count, substituting only provided names. replaceBlock inserts supplied XML instead of the range,
deleteBlock removes it. Missing ranges are unchanged. In the block-range divergence consume
complete paragraphs even when they have paragraph properties. PHP can leave unmatched elements
in these cases. No implementation should create invalid XML to match an observation.

cloneRow finds the first matching main-story row, duplicates it count times in place, and indexes
all its tokens as above. Zero removes the row. A restart cell extends the group through following
rows with a vertical continuation. cloneRowAndSetValues creates one indexed row group per map
and then sets the indexed names. Missing fields remain indexed. deleteRow removes the matching
row or the whole table if this is its only row. The observed single-row case with row properties instead leaves a grid. PHP recognizes fewer serializations of explicit
continue during deletion than cloning. The merged deletion fixture retains the second row.
Missing variable, missing enclosing row or missing table on deletion is an error.

## Interchange profiles

### Word 2007

Write an OPC ZIP with [Content_Types].xml defaults and part overrides. From _rels/.rels resolve
officeDocument and document properties. The main part relates to styles, numbering, settings,
font table and other support parts, plus every referenced story, image, embedding and chart.
Each story has its own relationships in the adjacent _rels directory. Use relative internal targets
and explicit External mode for external links. No dangling references. The main document contains
an ordered body. Paragraph properties precede runs, run properties precede text. Tables contain
properties, grid and ordered rows. Use the specific story roots hdr, ftr, footnotes, endnotes and
comments. Provide document defaults, named styles and necessary numbering definitions, without
copying producer-specific themes or templates. See the standard for required namespace bindings.
VML pictures and Office embeddings are transitional. Charts use DrawingML. All input strings
represent Unicode, regardless of ZIP order or XML encoding.

The reader loads styles and numbering, properties, body, running stories, notes, settings and
comments. It reconstructs paper, margins, columns, vertical alignment and section breaks. A
paragraph with a section boundary ends the prior section. It recognizes ordinary runs, tables
including nested cells, empty paragraphs, explicit page breaks, tabs, hyperlinks, ruby,
review ranges, selected legacy form fields, footnote/endnote references and pictures (VML
and DrawingML with fallback). Preserve simple character formatting including half-point sizes,
language, baseline and highlighting, paragraph spacing/indentation, pagination flags, edges and
basic table geometry. Read style names Title or Heading plus a digit as titles and numPr as a
list run with its level. An unstyled title may reappear as plain text. Ordinary paragraphs with
runs produce a TextRun even for one text node. An empty paragraph gives TextBreak. Word fields
can become PreserveText with braced instructions instead of computed values. Direct `m:oMath`
is recognized. The minimal math run in read-docx-source-math raises InvalidInputException,
while the writer's `m:oMathPara` fraction fixture returns an empty run.
Unsupported drawing details, embedded objects, full chart data, structured controls, bookmarks,
themes and arbitrary extensions have no lossless round trip. Reading editing protection retains
the mode, not a recoverable password. For boolean settings only the literal false reliably
clears a present flag. imageLoading false can leave the containing run empty.

### OpenDocument text

Write a ZIP with first uncompressed mimetype application/vnd.oasis.opendocument.text, a manifest,
content.xml, styles.xml, meta.xml and supporting settings. Use office:body/office:text, named
text:section elements, an initial section-break paragraph, named paragraph and span styles,
text:s with count for repeated spaces, text:tab and line breaks. Page breaks use paragraph styles.
Carry headings in text:h, hyperlinks in text:a, images as as-char draw:frame pointing into
Pictures, formulas as draw:object with separate FormulaN/content.xml MathML, tables as ordered
columns/rows/cells and edits as changed regions with matching markers. Rich list runs have
a writer, simple list items may disappear. Handle DATE, PAGE, NUMPAGES and FILENAME field
elements. Ruby reduces to base plus parenthesized reading. There is no general serialization
of Word forms, charts, notes, shapes or embedded Office objects.

The reader uses manifest, content and meta. It recognizes sections, heading outline levels,
paragraphs, spans, tab and counted spaces, flat list-item text at depth zero, some tracked
changes and linked formulas. A simple paragraph may give Text and a span paragraph a TextRun.
Recover title, subject, description, keyword, initial creator and last editor. Tables can disappear,
images become empty text, links lose destinations, page breaks can become empty paragraphs,
and span formatting, page masters, running stories and nested list levels are not reconstructed.
The ODT metadata case retains the default zoom of 100. Word returns the stored 125 as a string.

### RTF

Write an RTF group with version, character set, font and colour tables, document info and
section defaults. Use twips, half-point font sizes and positional table indexes. Default language
is 1036 unless theme language supplies a numeric code. Include section sizes, margins, running
stories, paragraph resets, grouped runs, paragraph and page breaks. Use cumulative cell right
edges, `\intbl`, cell and row terminators. Links use HYPERLINK instructions and displayed results.
Images use picture groups with type, target size and hex data. Simple lists can reduce to text.
Fields, titles and ruby have basic renderings. Word-only review structures, charts, controls,
math and notes are not preserved as equivalent interactive objects. Quote braces and backslash.
PHP uses a single positive Unicode scalar with `\uc0` even above 65535. Write signed 16-bit
units instead, two for supplementary characters, with the declared count of fallback characters.

The reader is text-oriented. Start one section and a run, start a new run at each `\par`
including a trailing one. Groups scope style state. Recognize b, i, strike, fs and the reference's
u underline interpretation. PHP can retain italic after i0 and expose raw fs26 as size 26.
It recognizes qc and sa but provides little paragraph layout. It skips font/color tables, info,
generator, picture and field-instruction destinations, leaving visible field results. Angle
brackets may become literal entity spellings. Do not rely on Unicode escapes, alternate code
pages, table structure, page/section layout or pictures surviving readback. The Unicode test
loses its non-ASCII text. Plain text in an invalid file can yield an empty run.

### HTML export and import

Export UTF-8 HTML with document metadata, style rules and a page-styled div per section.
Standalone text becomes p and styled inline runs become spans. Use headings, named anchors,
links, inline data images, table/tr/td, ruby with rp and rt, ins/del for changed text, numbered
note links and a note area. Standalone breaks can be nonbreaking-space paragraphs and page
breaks are zero-height divs with page-break-before. A list item can become an ordinary paragraph.
Headers, footers, Word fields, formulas, charts and embedded objects can be omitted. Optional
edit callback receives and returns the entire output string. Generic font defaults empty and
accepts serif, sans-serif, monospace, cursive, fantasy, system-ui, math, emoji or fangsong.
White space defaults empty and accepts normal, nowrap, pre, pre-line, pre-wrap, initial or inherit.
Invalid choices clear the corresponding setting.

The HTML reader opens one full document into a new section. Import can append a fragment
to an existing container. fullHTML defaults false (wrap in body), preserveWhiteSpace defaults
true (false removes inter-element blank nodes). PHP removes CR/LF, decodes entities and
expects XML-shaped HTML with a body and closed void elements. Malformed markup or missing
body may yield no content. It does not perform browser layout or run script.

* p creates a run, h1 through h6 a run styled Heading1 through Heading6. Unknown wrappers
  generally retain descendants. strong/b, em/i, u, sup and sub apply font properties. span
  and font inherit styling. br adds a break, hr a horizontal rule. a uses href and descendant
  text. A missing href does not terminate the import. ruby takes base text and rt.
  input type checkbox is checked only for checked="true". Place it at block level because
  it creates a run and nested runs can fail. Other input types are ignored.
* ul/ol establish numbering and li creates a list run. Nested lists increase depth. Positive
  start changes the first label, type 1, a, A, i or I selects decimal, lower/upper letters
  or lower/upper Roman. Unordered lists use bullets. Keep inline styling within items.
* table creates a table, tr in thead repeats as a header row. td and th use cell styles.
  colspan supplies gridSpan. rowspan does not synthesize continuations. A cell with inline
  children gets a run, a cell with paragraphs, headings, lists or nested tables accepts blocks.
  Row height sets exact height. Support align, lang, width, cellspacing, bgcolor, valign and
  numeric table border (pixels to twips). A class can name a table style.
* img takes src and optional width/height attributes in pixels or points converted to pixels.
  PHP reads float left/right from style for tight wrapping relative to the margin. CSS width
  and height alone may leave the original dimensions.
  Accept embedded data images and explicitly supplied resources. IMG_SRC_SEARCH and
  IMG_SRC_REPLACE allow literal source substitution. Do not grant document text ambient
  authority over the filesystem or network.
* Style rules support simple selector lookup, ID and class, then inline declarations. Trim
  names and values. Last declaration for a key wins. Unknown or malformed declarations
  normally disappear. Inherit character styling, keeping local borders, dimensions and
  spacing on their own block. No selector engine, external sheets or layout cascade is required.
* text-decoration recognizes underline and line-through. text-align maps center to center,
  justify to both, right to end and other values to start, exchanging start/end under RTL.
  direction rtl sets bidi and RTL. ruby-align supports center, start and space-between.
  display none or hidden marks hidden text. font-family uses the first comma-separated
  family with capitalized words. font-size uses CSS points. font-weight containing bold
  enables bold, numeric 700 alone does not. italic/oblique and small-caps select font-style
  and font-variant. color and background-color accept hex or RGB and affect ink and fill.
* line-height normal/inherit uses single spacing. Lengths request exact twips, percentages
  and numbers scale 240. letter-spacing maps to tracking and text-indent to first-line
  twips. margin sets both paragraph gaps, margin-top/bottom set one. padding and side
  padding affect cells. CSS width percentages use 50 units per percent, absolute lengths
  use twips and unitless numbers request auto. height sets an exact row height.
  border-color, border-width and border-style or per-edge shorthand set edges. PHP's
  shorthand recognizes size, colour, style in that order. none, dashed, dotted and double
  are special, ordinary lines are single. vertical-align middle means center, sub bottom,
  top and bottom pass through. page-break-after always inserts a page break.

### Word 97 binary

MsDoc reads a Compound Binary File. Validate directory and stream chains, locate WordDocument
and the 0Table or 1Table stream selected by the file information block. Interpret offsets in
the stream specified by MS-DOC. Character positions and file offsets are different units.
Use the piece table for compressed and UTF-16 ranges, section descriptors, font information
and paragraph/character formatting runs. CR separates paragraphs. Preserve ordinary text
fragments, empty lines, recognized emphasis and sizes, basic quoted HYPERLINK fields
and recognized inline image records. The three original Word 97 files exercise a single
word, two paragraphs and bold text between plain runs. This is a partial importer. There
is no promise of full piece-table coverage, table layout, styles, drawing layers, fields,
running stories, revisions or encrypted input. A non-CFB file fails. There is no binary writer.

## Compatibility details and acceptance decisions

The Text helpers validate UTF-8 (including empty), retain valid text and convert invalid byte
strings as Latin-1. Strip one leading underscore from a style key. Format decimal output with
a period, requested decimal places, no grouping and half-up rounding. Character creation takes
a scalar number, UTF-8 decoding exposes scalar values and the RTF text helper emits ASCII
literally and non-ASCII as Unicode controls without BOM. The reference's legacy decoder assumes
at most three bytes in some paths. Use proper scalar handling for supplementary characters.
The OOXML helper maps controls 0 through 19 decimal except tab, LF and CR to uppercase
four-digit _xHHHH_ markers and back. The observation for _x001F_ remains literal.
Validate all XML characters independently when writing.

The older Drawing conversions default to zero. Match the unit helper except where measured
otherwise. The 96-pixel observation gives 65.066666 points, corresponding to approximately
0.67777777 point per pixel. The old point-to-pixel factor is 1.333333333. The old centimetre
uses 566.928 twips and old twips-to-pixels rounds after division by 15.873984. Use these
only for the legacy calls. Prefer the standard conversion for actual dimensions.

For the comparison, observe these distinctions.

* Page margins and column gaps are distances. Font size and kerning use half points on the
  wire. Cell widths and table percentages have different units, even for the same integer.
* Settings omit mirrorMargins, autoHyphenation and doNotHyphenateCaps when unspecified.
  Other ordinary switches are explicit true/false in Word output. Theme language defaults
  en-US. An explicit language record without Asian or bidi choices fills them with x-none.
  Global RTL supplies the fallback for both paragraph bidi and run rtl. Locale names do not
  set the numeric language ID automatically.
* Use Word ST_Underline spellings, including double and wavyDouble for double lines. PHP may
  pass a nonstandard string through. Accept valid inputs without silently converting a
  double underline to single. Colour setters are distinct from the RGB conversion helpers.
* REF option values IncrementAndInsertText, CreateHyperLink, NoTrailingPeriod,
  IncludeAboveOrBelow, InsertParagraphNumberRelativeContext,
  SuppressNonDelimiterNonNumericalText and InsertParagraphNumberFullContext request
  f, h, n, p, r, t and w respectively. Unknown REF option values add no switch.
  Page and date format strings are written through. This is a formatter, never a calculator.
* Charts cycle a supplied palette in point order across series. Non-scatter categories use
  string literals, values numeric literals, point indices start at zero. Unequal sequence
  lengths are recorded independently by PHP. A scatter series has xVal and yVal instead.
  PHP writes xVal as string literals even for numbers. Use numeric literals for numeric X.
* Restrict independent comparisons to the semantics specified in each case. Use the actual
  bookmark name (_Toc plus index) in PAGEREF. PHP emits the index alone. Emit the missing
  character styleId from its name and use numeric comment/revision identifiers. The reference
  may generate hexadecimal labels. Verify cross-references before normalizing. Normalize page
  size to integer twips. These changes, whole-block replacement, merged/last row deletion,
  RTF Unicode and delegated PDF rendering are listed in the matrix.
* The planned row deletion rule counts actual rows regardless of row-property children.
  Treat an empty vMerge and an explicit continue identically. If deleting a restart, remove
  its continuation group and remove the table when no rows remain. Keep the PHP result
  available for comparison even where a standard-conforming native result is different.

## Provenance log

| Role | Session | Date | Evidence and handover |
| --- | --- | --- | --- |
| Specification | Bowerbird SI specification writer | 2026-12-30 | Inspected the pinned PHPWord source, tests and documentation and the math dependency. Wrote the behaviour contract, original inputs, observation harness and threat model. The implementation session receives this contract, public standards, published documentation and normalized observations only. |
| Implementation | Bowerbird SI implementation session | 2026-12-30 | Worked from the specification, synthetic cases and normalized observations. Used the oracle as a command only. The orchestrator clarified table widths, literal block markers and content preservation in prose. Editing restrictions follow the Office interoperability notes and MS-OFFCRYPTO. Both ports compare the same 839 cases and 20,000 generated inputs. |
