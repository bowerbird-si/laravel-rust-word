# Word conformance, format 1

The Rust repository owns the PHP observations. Both implementations use the same JSON
case and fixture bundles and the same three binary inputs. Copy both cases and fixtures at
one commit. The count is the sum of cases in all fixture bundles. Compare by unique id.

The spec writer owns the reference harness. Implementers must stay out of `php/`, including
installed sources. Run the wrapper from the repository root on trusted recipes only. It prints
one JSON result for a single case or a cases object for a bundle. Install the locked dependencies
by regenerating once. The kit runs the pinned image and verifies the committed files.

```sh
scripts/kit parity regenerate
scripts/kit parity check
python3 conformance/generate_cases.py --seed 33 --count 2000 > cases-v1.json
conformance/oracle cases-v1.json > observations-v1.json
```

The local wrapper requires PHP 8.4 with DOM, GD, ZIP, XML, XSL and mbstring. Use it for
exploration only. Regeneration is authoritative. Record version and generator in generated_by.
The Python generator uses a private seeded standard Random instance. Keep the emitted input
file when comparing across Python versions. The harness executes trusted method names and
may read local resources. Never pass arbitrary uploads as recipes. Paths above are examples,
choose a scratch directory outside version control for transient output.

## Inputs

UTF-8 JSON. A bundle has a cases array. Each case has a unique string id, optional ability label
and one of the following operations. Maps of options and replacements have insertion order.
Missing lists/maps are empty. No current time or file identity forms part of the comparison.

* convert holds a public converter name and input. helper holds Text or Drawing, operation and
  an argument list. Results are scalars or vectors. Round floating results to six decimal places
  with halves away from zero. Keep strings distinct from numbers.
* Otherwise start a document with escaping enabled unless defaults.OutputEscapingEnabled
  overrides it. defaults is a map of global setting names. info, settings, proof, view and
  protection are property maps. compat gives the mode, lang an ordered Latin/East Asian/bidi
  tuple, custom a list of name/value/optional-type tuples. register is an ordered list of
  document style calls, each with the operation name followed by positional arguments.
* nodes is a list of ordered creation records. Each record has kind, positional arguments,
  children, then a property map. Omit trailing fields when empty. Section takes an optional
  page map. Header/Footer take a type. Text takes value, font and paragraph. TextRun takes
  paragraph. Title takes value, depth and page. Link takes target, display, font, paragraph
  and internal. ListItem takes text, depth, font, list and paragraph. ListItemRun takes depth,
  list and paragraph. Table takes style, Row height and style, Cell width and style. Tab
  records give type, position and leader. Table indent is value/type. All other arguments
  follow the [specification](../design/SPEC.md). Children are appended in order before applying
  properties. Chart children are additional [categories, values, name] tuples. reverse sorts
  sections by descending original ID. note sets first-section footnote properties.
* Remove takes a zero-based child key. CommentRange takes message and inclusive first/last
  child keys, uses author Editor and initials E. Change takes text and INSERTED or DELETED.
  Both use 2000-01-01 UTC. Formula arguments are ordered atoms [id, text], [num, number],
  [op, symbol], [fraction, numerator, denominator] or [power, identifier, exponent].
  Ruby takes base string, reading and properties. Import takes HTML, optional full-document
  flag and whitespace flag. TILE is the local synthetic image.
* Image and Watermark use tile (a solid 6 by 3 RGB PNG, channels 40, 120, 190), bytes for the
  same image in memory, or missing. OLEObject doc uses ink.doc. The three DOC files were
  created for these tests with LibreOffice Writer 26.8, MS Word 97 export. ink contains
  “Ink”, lines contains “First line” and “Second line” on separate lines, lake contains
  “Quartz lake” with lake bold, then “North 72”. No reference examples or assets are used.
* format selects Word2007 (default), ODText, RTF or HTML. writer gives writer settings.
  input instead supplies a literal input file, binary selects a named DOC file. body replaces
  the contents of w:body or office:text with the given original XML fragment before processing.
  read loads the resulting file with the named reader and optional reader properties. inspect
  adds named metadata observations. extract requests reader variable extraction.
* template is an ordered array of calls [operation, argument, …] on a fresh DOCX working
  copy. delimiters gives the opening and closing strings after load. check inserts a leading
  unchecked Word 2010 checkbox SDT with the default flag macro as text. setComplexValue
  supplies a bold run and setComplexBlock a single row/table with one cell of width 1200,
  both with the supplied text. setImageValue supplies the tile plus the specified options,
  deferred when lazy. setChart uses the given type, categories A and B and values 3 and 7.
  applyXslStyleSheet takes the supplied trusted stylesheet. Record before and after counts in
  discovery order (empty is []), then parts after saving. No other macro state carries over.

## Output comparison

Each fixture entry is an object containing id and out. Compare values recursively, arrays in
order, maps by key except discovery order above. Empty PHP maps are represented by [].
An error object contains the short exception category. Map native equivalents by meaning.
InvalidArgumentException is a rejected value, InvalidStyleException an invalid style,
BadMethodCallException illegal placement, InvalidImageException and InvalidObjectException
invalid assets, NotImplementedException unsupported math. Exception denotes the scenario's
file, factory, header/footer or row error. UnexpectedValueException means the generated package
or XML could not be decoded by the observer. The reference call itself may have returned normally.
Apply documented divergences with separate assertions on the corrected output. Never discard an
entire case merely because one attribute differs.

### Packages

1. Ignore ZIP layout, compression, entry ordering and timestamps. Map part paths without a
   leading slash to [media type, tree]. For OPC, overrides beat extension defaults, unknown
   is ?. For ODT use the manifest file-entry media-type by full-path. Compare main document
   body, numbered headers and footers, footnotes, endnotes, comments, numbering and numbered
   charts, or ODT content body and formula object content. Omit empty comments and numbering.
   Include extra paths listed in parts. Use the fixture's part names as logical labels. When
   names differ, align by source relationship role and first use, then consistently rename
   targets and keys. No need to mimic the producer's part counters.
2. Resolve r:id, r:embed, r:link and o:relid in the owning part's adjacent relationships.
   A missing ID reads unresolved. External targets become [external, exact URI]. Internal
   targets resolve against the source directory, folding dot segments. Return the final
   component of the relationship type URI, target media type and target existence as a triple,
   followed by target path for XML. Compare binary assets by role/type/presence here. Verify
   decodability, dimensions and contents independently in native tests. Do not copy previews.
3. Parse XML with namespaces. Use conventional prefixes in the fixtures as aliases for expanded
   names. A port must resolve its own prefixes by URI, including the default namespace.
   Unprefixed names in extended and custom properties use the corresponding part namespace.
   Each tree is [qualified name, attributes, child, …]. Attribute keys sort lexically. Values
   are decoded strings except for resolved links. Ignore comments, declarations, processing
   instructions and namespace declarations. Keep child element and text order. Drop whitespace-only
   text except in w:t, w:delText, w:instrText, m:t, text:p, text:span, p and span. Preserve other
   text verbatim after XML parsing. Round w:pgSz width and height to whole twips.
4. Discard w:nsid, text:sequence-decls, Application, dcterms:created, dcterms:modified, dc:date,
   meta:creation-date, meta:generator, w:clrSchemeMapping, w:rsids and c:printSettings subtrees.
   Drop xml:space, xml:id, draw:name, table:name, table:style-name, text:id, text:change-id,
   ShapeID, ObjectID, o:spid, w:date, w:authorId, w:rsidR, w:rsidRDefault, w:rsidP, w14:paraId,
   w14:textId, w:hash and w:salt. Drop id on v:shape, v:rect, v:line, wp:docPr and pic:cNvPr,
   w:val on w:id and w:id on w:ins and w:del. Renumber comment IDs by first occurrence from
   zero across range markers, references and definitions. The cases have one comment each.
   In import cases only, replace generated checkbox names (checkbox plus six lowercase hex
   digits) with checkbox plus the zero-based ffData position in the part.
   Check relationship and marker pairing separately before discarding opaque IDs.
5. For word/styles.xml keep defaults and only styles listed in styles, using w:name as styleId
   when absent. In word/numbering.xml without explicit register calls retain only levels whose
   ilvl is used in the main document and only start and numFmt children within those levels.
   This measures list behaviour without including preset tables. Explicitly defined levels retain
   all properties. Stable sequential IDs are logical numbers, align consistent references when
   the native writer numbers them differently.
6. Only the selected observations are fixtures. Validate required but unobserved parts, resource
   bounds, namespace correctness, distinct references, style inheritance, display and metadata
   separately. Do not treat omission from the projection as permission to omit a feature.

### Other observations

HTML uses the parsed UTF-8 body with the same tree shape. Inline styles become trimmed
name/value maps split at semicolons and first colon, last wins. Replace image data URLs with
their data:image/type prefix. Parse data-phpword-prop JSON and omit changed.id and changed.date.
RTF returns the writer's ordered font and colour lists, then tokens from the first sectd through
the closing group. Braces are separate tokens. A backslash introduces a letter word including
an optional signed decimal argument and consumes one optional delimiter space, or quotes a
single symbol. Other consecutive characters form one token up to a brace, backslash, CR or LF.
Ignore raw CR/LF and replace long picture hex tokens (80 or more digits) by image. Preserve
literal text spaces. Compare the Unicode divergence separately using decoded characters.

Reader observations use kind and available scalar Text, Source (except image paths), Depth,
Width, Height, Name, Type and Value. Capture truthy direct font isBold, isItalic,
isStrikethrough, getUnderline (except none), getSize, getColor and getName. change is type
and author when present. Include nonempty Sections, Headers, Elements, Rows, Cells and Footers
recursively in order. TextRun.Text concatenates direct text children and ruby as base followed by a space and
the annotation in parentheses. It skips links and breaks. Keep its child observations
too. Numeric-looking strings from XML may remain strings. inspect entries use their literal
property paths. These observations measure reconstructed content, not a second serialization.

### Supplemental template checks

The comparison uses a trusted application callback for the XSLT case. Install Python lxml
in the test environment or point WORD_XSLT_PYTHON at a Python interpreter with lxml.
The callback disables external resources. No XSLT engine ships with the library.

For the four malformed block observations, block-originals.json uses an absent placeholder
to leave the original document unchanged. Run the same oracle on it to regenerate
block-observations.json. The comparison replaces only complete marker paragraphs and
the content between them, then checks the entire result, including the other stories.

### Generated comparison

Use a fresh scratch directory. Keep each generated input bundle as a JSON file
and the matching oracle result beside it with the suffix .out. Seeds 33 through
72 with 500 cases each give 20,000 documents across the writers, templates,
readers, charts and formulas. Generate the observations in the Rust checkout.
Give both comparison runs the same directory.

For chart titles containing XML metacharacters the reference can fail before
returning a tree. The companion run changes only the title. The comparison
requires the exact placeholder at the chart title location, restores the input
string there and compares the entire tree. The original observation stays intact.

```sh
python3 conformance/chart_titles.py "$dir" "$scratch/titles.json"
conformance/oracle "$scratch/titles.json" > "$dir/chart-titles.out" 2>/dev/null
python3 conformance/compare.py rust "$scratch/fixed-report.json"
python3 conformance/compare.py rust "$scratch/generated-report.json" --generated "$dir"
```

Keep the reports and the title input outside the bundle directory. The report
counts a named correction only when the complete comparison succeeds. The 180
unit and colour conversions run in the native conversion test suite.
