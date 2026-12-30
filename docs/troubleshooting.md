# Troubleshooting

Check the template markers, selected format and document limits when a value is missing or a file does not convert.

## A value stays blank or unchanged

List the variables with `variables` before filling the template. Match the spelling and case. A value limit of zero replaces nothing. Use `-1` to fill every occurrence.

## A block does not repeat

Put the opening and closing markers in separate paragraphs in the main document. Include a slash in the closing marker. Keep the line items between those paragraphs.

## The reader reaches a limit

Inspect the inner error of `std::io::Error` with `get_ref` and `downcast_ref::<laravel_rust_word::LimitError>`. The fields are `resource` and `threshold`. A small compressed file can contain a large XML part. Review the [limit table](security.md#package-read-limits) and raise only the relevant setting for a trusted file.

## A converted document looks different

Conversion rebuilds the document from supported content. Use template editing to retain existing package parts. Word 97 is input only. Read [what survives a conversion](getting-started.md#what-survives-a-conversion) before choosing an output format.
