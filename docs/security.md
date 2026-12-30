# Working with documents

Use this development version with trusted templates and synthetic test files. The writers escape literal text. Editing a DOCX preserves unrelated parts, including embedded files, external references and potentially active content. A macro replacement is not a sanitization step.

Pass image bytes through the application. Do not turn a path or URL taken from a document into a filesystem read or a request. The image supplier is called only when a matching name is present.

Choose the download name and storage destination in application code. Finish serialization before sending response headers. If you need a password to open a file, use an encryption tool. Word editing modes only request restrictions from a compatible editor.

Only use the XML replacement methods with markup your application controls. The story transformation callback receives document XML. If you connect an XSLT engine, choose the stylesheet in your application, disable external documents, includes, file and network access and extension functions, and enforce time and output limits. Return an error to discard every edit in the batch.

## Package read limits

Readers and templates take the same `PackageLimits` options. Zero keeps the default. A positive value selects a limit up to the ceiling. Each format applies the limits relevant to it. Templates edit XML directly, so they do not build a document model. A smaller node limit also bounds model nodes.

For example, `let limits = PackageLimits { input_bytes: 4 << 20, entries: 256, ..Default::default() };` sets a 4 MiB input budget and a 256-entry maximum. Pass it to `Template::open_with_limits`, `Document::from_docx_with_limits` or `Document::from_odt_with_limits`. The inner I/O error can be downcast to `LimitError`.

| PackageLimits field | Default | Ceiling | Counts |
| --- | ---: | ---: | --- |
| `input_bytes` | 32 MiB | 128 MiB | Input stream |
| `entry_bytes` | 32 MiB | 128 MiB | One expanded ZIP entry |
| `expanded_bytes` | 128 MiB | 512 MiB | All expanded entries |
| `entries` | 4,096 | 16,384 | ZIP entries |
| `nodes` | 1,000,000 | 4,000,000 | XML nodes across parts, or HTML tree nodes |
| `model_nodes` | 300,000 | 1,000,000 | Imported document objects and traversal work |
| `text_bytes` | 32 MiB | 128 MiB | Text and copied metadata |
| `relationships` | 100,000 | 400,000 | Package relationships |
| `image_bytes` | 16 MiB | 64 MiB | One encoded picture |
| `pixels` | 50 million | 100 million | One picture |
| `document_pixels` | 250 million | 500 million | Distinct pictures in a document |
| `depth` | 128 | 128 | Nested elements or groups |
| `attributes` | 256 | 256 | Attributes per element |
| `output_bytes` | 128 MiB | 128 MiB | Serialized output |

A repeated header or note consumes the model budget on each import. Each image placement costs one node. Identical encoded pictures share the picture budget. Different ZIP entries still count towards archive expansion. The reader decodes one picture at a time and retains its encoded bytes. Word run formatting names have a separate 255-character limit.

Page counts depend on the layout. A test document with 1,000 pages of edited paragraphs used about 442,000 XML elements. A table on every page took 1.76 million elements and a 39 MiB XML part. For that trusted file, we used `PackageLimits { entry_bytes: 64 << 20, nodes: 4_000_000, model_nodes: 1_000_000, ..Default::default() }`. Reading it peaked at about 538 MiB, roughly 306 MiB per million XML elements on a 64-bit machine. Text nodes also count against the node limit. Pictures, templates and serialization can change peak memory substantially.

For untrusted uploads, cap the request size before reading it. Lower the limits to fit the expected document type. Use a worker with memory and time limits and restrict concurrent reads. Smaller output limits check the completed buffer before delivery and do not cap process memory.

Use `Format::read_with_limits` to limit stream input, `Picture::with_limits` for image construction and `Writer::limits` for delivery. To refuse declared external relationships, macros, controls, embedded packages, `altChunk` and DDE, DDEAUTO, INCLUDE, INCLUDETEXT, INCLUDEPICTURE, LINK, IMPORT or DATABASE fields, call `reject_active_content` before editing a template. This check cannot establish that an arbitrary upload is safe. Use `part` for inspection and reserve `replace_part` for trusted package data.

To restrict editing, choose an editing mode and call `Settings::set_editing_password`. An omitted salt generates 16 random bytes. Zero selects 100,000 iterations. The SHA-1 verifier exists for compatibility with Word. It provides no confidentiality.

Report problems privately as described in [the security policy](../SECURITY.md).
