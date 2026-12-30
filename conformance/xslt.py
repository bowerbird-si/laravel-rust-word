"""Trusted fixture adapter for the optional application-supplied XSLT callback."""
import sys
from lxml import etree

parser = etree.XMLParser(resolve_entities=False, load_dtd=False, no_network=True)
style = etree.fromstring(sys.argv[1].encode(), parser)
for element in style.iter():
    if element.tag in ("{http://www.w3.org/1999/XSL/Transform}import",
                       "{http://www.w3.org/1999/XSL/Transform}include"):
        raise ValueError("external stylesheets disabled")
engine = etree.XSLT(style, access_control=etree.XSLTAccessControl.DENY_ALL, regexp=False)
doc = etree.fromstring(sys.stdin.buffer.read(), parser)
sys.stdout.buffer.write(etree.tostring(engine(doc), encoding="UTF-8"))
