from corrections import difference, standard_tables


def test_table():
    width = {"w:type": "dxa", "w:w": "1400"}
    table = ["w:tbl", [], ["w:tblGrid", [], ["w:gridCol", width]], ["w:tr", [], ["w:tc", [], ["w:t", [], "original"]]]]
    expected = {"word/document.xml": ["type", ["w:body", [], table]]}
    assert standard_tables(expected) == ["grid-column-width-only", "required-table-properties"]
    assert table[2] == ["w:tblPr", []]
    assert width == {"w:w": "1400"}
    assert standard_tables(expected) == []
    actual = ["w:tbl", [], table[2], table[3], ["w:tr", [], ["w:tc", [], ["w:t", [], "changed"]]]]
    assert difference(table, actual) == ["/4/2/2/2", "'original'", "'changed'"]


if __name__ == "__main__":
    test_table()
