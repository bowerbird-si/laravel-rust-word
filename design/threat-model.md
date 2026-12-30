# Document trust boundaries

Both libraries must accept an untrusted byte stream without granting access to local files,
the network, a shell or the host office suite. The application owns the destination, temporary
directory, resolver, trusted markup and templates it explicitly chooses to trust. Treat even
a trusted template's data, embedded content and relationship targets as untrusted. Protect
the caller's memory, CPU time, filesystem, credentials, output integrity and downstream readers.

## Resource contract for the implementer

Proposed initial limits for both languages are 32 MiB input, 128 MiB total expanded data,
32 MiB per archive entry, 4096 entries, 128 nested elements/groups, 256 attributes per element,
100,000 relationships, one million model nodes, 16 MiB per image, 32 million decoded pixels
per image and 128 MiB serialized output. Test and revise these together on representative
documents before release. Missing, zero or negative overrides keep defaults. Use checked sizes
and cumulative budgets for all streams, text, pixels, generated clones, visitor work and output.
Count failed attempts, repeated references and intermediate results. Bounds apply before allocation,
growth, decompression, decoding and recursion. A small input can request a large expansion.

Return a typed limit error with the resource and threshold. Never silently convert it to an
empty document, skip it in a tolerant reader, or expose a partial successful save. Preserve
cancellation and underlying I/O errors. Avoid copying subtrees for lookups or scanning the whole
document for each relationship or token. Index once, share immutable values, and charge processing
to a document-wide work budget. Cover destruction, cloning, diagnostics and serialization in
depth limits. Release temporary files and handles on every failure. Use private temporary storage,
unique files, restrictive permissions and a final atomic replacement where supported.

## Ingestion

| Input | Controls and failure behaviour |
| --- | --- |
| DOCX and ODT | Inspect the ZIP directory and verify entries as read. Bound compressed and actual expanded bytes, expansion ratio, nested packages and paths. Reject inconsistent sizes, failed CRC, duplicates after canonicalization, encrypted or unsupported entries, special files, symlinks, drive and absolute archive names, NUL, backslashes and traversal. Never extract into the working directory. |
| OPC and ODF links | Resolve internal targets against their source part according to the package standard. Reject escapes after decoding, ambiguous encodings and invalid references. Use bounded graph traversal with cycle detection. Never dereference external relationships. Keep permissible hyperlinks as data. |
| XML, MathML and HTML | Disable DTDs, entity definitions, external resolution, XInclude, schema downloads and stylesheet processing instructions. Limit namespaces in scope, token length, text and total nodes. Resolve names by namespace and local name, interning declarations once. Reject malformed structure without recursive recovery loops. |
| Images and objects | Default to package bytes. Paths and URLs require an explicit application resolver. Bound redirects and bytes there, reject local and special network destinations and validate every hop. Check MIME, dimensions, frames and decoded pixel totals before decoding. Limit data URLs before and after base64. Keep embedded objects opaque. No macro execution, field evaluation or launch actions. |
| RTF | Bound group depth, control-word and numeric lengths, destination skips, binary data and picture hex. Check remaining bytes before binary skips. Scope code pages and Unicode fallback counts. Reject incomplete escapes, invalid lengths and unterminated groups. Ignore unsupported destinations without evaluating objects. |
| Word 97 | Validate CFB signatures, sector sizes, FAT/DIFAT, mini-stream and directory chains. Bound each offset, count, record length and piece range against its stream. Detect cycles, repeated chains and overlaps. Check formatting runs, table indices and code-unit boundaries. Reject encrypted and unsupported variants explicitly. |
| Templates | Treat names and delimiters as literal text. Reject empty delimiters, ambiguous nesting and unbounded expansion. Validate projected row, cell, relationship, byte and node counts before cloning. No implicit XML, macros, includes or expressions in values. Trusted transformations must disable file/network access, imports, extension functions and external documents, with execution and output limits. |

## Publication

Ordinary text, field values, authors, names, colours, URLs and alt text need context-specific
encoding. Validate XML characters and names, escape attribute and element contexts exactly once,
and preserve literal whitespace. Use typed field switches and validated CSS properties. Never
interpolate data into executable instructions or raw HTML. Reject active URL schemes, handlers
and scriptable media. Quote RTF controls, backslashes and braces, encode Unicode as signed
UTF-16 with correct fallback and prohibit untrusted destinations. Require an explicit trusted
API for raw XML, pre-escaped text or HTML callbacks. A template round trip may preserve active
content. Inform callers and provide a reject policy for macros, external links and objects.
Editing protection is advisory. Do not log passwords, input bodies, embedded paths or replacement
values. Set correct attachment types and safe filenames in the framework layer.

## Evidence required before shipping

Use independent fuzz targets for package/XML, binary streams, HTML/RTF and template edits.
Test empty, boundary, over-limit, truncated and malformed cases, cancellation, simultaneous documents,
repeated references, nested clones, multibyte text and invalid encodings. Exercise each limit in
isolation and combined, including maximum integer overrides. Assert bounded growth at n, 2n and
4n, no panics on a small stack, no network or filesystem reads via document text, no residual
temporary content and parseable output after escaping. Reopen outputs with independent readers
and validate relationship integrity. The reference oracle runs only trusted recipes and is never
an upload service. These are design requirements, not claims about a shipped implementation.
