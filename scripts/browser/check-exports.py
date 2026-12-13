"""Verify the two page downloads from the local Dispatch browser test."""

import csv
from decimal import Decimal
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile


def verify_exports():
    with Path("build/live-shipments.csv").open(encoding="utf-8", newline="") as stream:
        csv_rows = list(csv.reader(stream))
    assert len(csv_rows) == 101
    assert csv_rows[0] == ["Shipment", "Customer", "Destination", "Service", "Status", "Units", "Freight"]
    assert csv_rows[1][0] == "SH-000000" and csv_rows[-1][0] == "SH-000099"
    with ZipFile("build/live-shipments.xlsx") as archive:
        assert archive.testzip() is None
        strings = ElementTree.fromstring(archive.read("xl/sharedStrings.xml"))
        values = ["".join(node.itertext()) for node in strings]
        sheet = ElementTree.fromstring(archive.read("xl/worksheets/sheet1.xml"))
    assert sheet.find(".//{*}pane").get("state") == "frozen"
    assert sheet.find("{*}autoFilter").get("ref") == "A1:G101"
    rows = sheet.findall(".//{*}row")
    assert len(rows) == len(csv_rows)
    for i, (row, expected) in enumerate(zip(rows, csv_rows, strict=True)):
        for j, (cell, text) in enumerate(zip(row, expected, strict=True)):
            value = cell.findtext("{*}v")
            if i and j >= 5:
                assert cell.get("t", "n") == "n" and Decimal(value) == Decimal(text)
            else:
                assert cell.get("t") == "s" and values[int(value)] == text
    print("Verified 100 shipments across both downloads, including numeric Excel cells")


if __name__ == "__main__":
    verify_exports()
