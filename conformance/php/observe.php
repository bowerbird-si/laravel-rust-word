<?php
// Compare selected document facts, never archive bytes or stock support files.
function xmlDoc(string $s): DOMDocument {
    $doc = new DOMDocument();
    if (!$doc->loadXML($s, LIBXML_NONET)) throw new UnexpectedValueException('invalid XML');
    return $doc;
}

function tree(DOMElement $e, array $rels = [], bool $html = false): array {
    $attrs = [];
    foreach ($e->attributes as $a) {
        $key = $a->nodeName;
        $v = $a->value;
        if ($key==='w:id' && str_starts_with($e->nodeName,'w:comment')) {
            global $commentIds;
            $v=$commentIds[$v]??=(string)count($commentIds);
        }
        if (in_array($key,['ShapeID','ObjectID','table:name','table:style-name'])) continue;
        if ($key==='data-phpword-prop') {
            $data=json_decode($v,true);
            unset($data['changed']['id'],$data['changed']['date']);
            $v=$data;
        }
        if ($e->nodeName==='w:id' && $key==='w:val') continue;
        if (in_array($e->nodeName,['w:ins','w:del']) && $key==='w:id') continue;
        if (in_array($key,['text:id','text:change-id','xml:id'])) continue;
        if (in_array($key,['draw:name','w:date','w:authorId','xml:space','w:rsidR','w:rsidRDefault','w:rsidP','w14:paraId','w14:textId','o:spid','w:hash','w:salt'])) continue;
        if ($key==='id' && in_array($e->nodeName,['v:shape','wp:docPr','pic:cNvPr','v:rect','v:line'])) continue;
        if (in_array($key,['r:id','r:embed','r:link','o:relid'])) $v=$rels[$v]??'unresolved';
        if (is_string($v) && str_starts_with($v,'data:image/')) $v=explode(';',$v)[0];
        if ($key==='style' && $html) {
            $css=[];
            foreach (explode(';',$v) as $rule) {
                if (str_contains($rule,':')) {
                    [$k,$val]=explode(':',$rule,2);
                    $css[trim($k)]=trim($val);
                }
            }
            ksort($css);
            $v=$css;
        }
        if ($e->nodeName==='w:pgSz' && in_array($key,['w:w','w:h'])) $v=(string)round((float)$v);
        $attrs[$key]=$v;
    }
    ksort($attrs);
    $node=[$e->nodeName,$attrs];
    foreach ($e->childNodes as $child) {
        if ($child instanceof DOMElement) {
            if (in_array($child->nodeName,['m:mathPr','w:nsid','text:sequence-decls','Application','dcterms:created','dcterms:modified','dc:date','meta:creation-date','meta:generator','w:clrSchemeMapping','w:rsids','c:printSettings'])) continue;
            $node[]=tree($child,$rels,$html);
        } elseif ($child instanceof DOMText && (trim($child->data)!=='' || in_array($e->nodeName,['w:t','w:delText','w:instrText','text:p','text:span','m:t','p','span']))) {
            $node[]=$child->data;
        }
    }
    return $node;
}

function packageFacts(string $path, array $case): array {
    global $commentIds;
    $commentIds=[];
    $zip=new ZipArchive();
    if ($zip->open($path)!==true) throw new UnexpectedValueException('archive');
    $types=$defaults=$parts=[];
    $odt=$zip->locateName('content.xml')!==false;
    $index=xmlDoc($zip->getFromName($odt?'META-INF/manifest.xml':'[Content_Types].xml'));
    foreach ($index->documentElement->childNodes as $n) {
        if (!$n instanceof DOMElement) continue;
        if ($odt) $types[$n->getAttribute('manifest:full-path')]=$n->getAttribute('manifest:media-type');
        elseif ($n->localName==='Default') $defaults[$n->getAttribute('Extension')]=$n->getAttribute('ContentType');
        else $types[ltrim($n->getAttribute('PartName'),'/')]=$n->getAttribute('ContentType');
    }
    $mime=fn($p)=>$types[$p]??$defaults[pathinfo($p,PATHINFO_EXTENSION)]??'?';
    for ($i=0;$i<$zip->numFiles;$i++) {
        $p=$zip->getNameIndex($i);
        if (!preg_match('~^(word/(document|header\d+|footer\d+|footnotes|endnotes|comments|numbering|charts/chart\d+)|content|(?:Object |Formula)\d+/content)\.xml$~',$p)
            && !in_array($p,$case['parts']??[])) continue;
        $rels=[];
        $r=$zip->getFromName(dirname($p).'/_rels/'.basename($p).'.rels');
        if ($r!==false) {
            foreach (xmlDoc($r)->getElementsByTagName('Relationship') as $rel) {
                $target=$rel->getAttribute('Target');
                $kind=basename($rel->getAttribute('Type'));
                if ($rel->getAttribute('TargetMode')==='External') $dest=['external',$target];
                else {
                    $segments=[];
                    foreach (explode('/',str_starts_with($target,'/')?$target:dirname($p).'/'.$target) as $seg) {
                        if ($seg==='..') array_pop($segments);
                        elseif ($seg!=='' && $seg!=='.') $segments[]=$seg;
                    }
                    $name=implode('/',$segments);
                    $dest=[$kind,$mime($name),$zip->locateName($name)!==false];
                    if (str_ends_with($name,'.xml')) $dest[]=$name;
                }
                $rels[$rel->getAttribute('Id')]=$dest;
            }
        }
        $doc=xmlDoc($zip->getFromName($p));
        $root=$doc->documentElement;
        if ($p==='word/document.xml') $root=$doc->getElementsByTagName('body')->item(0);
        if ($p==='content.xml') $root=$doc->getElementsByTagName('body')->item(0);
        if (($case['ability']??'')==='import') {
            foreach ($root->getElementsByTagName('ffData') as $position=>$field) {
                $name=$field->getElementsByTagName('name')->item(0);
                if ($name && preg_match('/^checkbox[0-9a-f]{6}$/', $name->getAttribute('w:val'))) {
                    $name->setAttribute('w:val', 'checkbox'.$position);
                }
            }
        }
        if ($p==='word/styles.xml') {
            foreach (iterator_to_array($root->childNodes) as $s)
                if ($s instanceof DOMElement && $s->localName==='style') {
                    $id=$s->getAttribute('w:styleId') ?: $s->getElementsByTagName('name')->item(0)?->getAttribute('w:val');
                    if (!in_array($id,$case['styles']??[])) $root->removeChild($s);
                    elseif ($id) $s->setAttribute('w:styleId',$id);
                }
        }
        if (in_array($p,['word/comments.xml','word/numbering.xml']) && !$root->childElementCount) continue;
        if ($p==='word/numbering.xml' && !isset($case['register'])) {
            // Observe only the format and start at the levels exercised by this document.
            $usage=[];
            $main=xmlDoc($zip->getFromName('word/document.xml'));
            foreach ($main->getElementsByTagName('numPr') as $n) {
                $depth=$n->getElementsByTagName('ilvl')->item(0)?->getAttribute('w:val')??'0';
                $usage[$depth]=true;
            }
            foreach (iterator_to_array($root->getElementsByTagName('lvl')) as $level) {
                if (!isset($usage[$level->getAttribute('w:ilvl')])) {
                    $level->parentNode->removeChild($level);
                } else {
                    foreach (iterator_to_array($level->childNodes) as $child)
                        if (!in_array($child->localName,['start','numFmt'])) $level->removeChild($child);
                }
            }
        }
        $parts[$p]=[$mime($p),tree($root,$rels)];
    }
    $zip->close();
    ksort($parts);
    return $parts;
}

function readFacts($node): array {
    $type=(new ReflectionClass($node))->getShortName();
    $out=['kind'=>$type];
    foreach (['Text','Source','Depth','Width','Height','Name','Type','Value'] as $key) {
        $method='get'.$key;
        if (!method_exists($node,$method) || ($type==='Image' && $key==='Source')) continue;
        $v=$node->$method();
        if (is_scalar($v)) $out[$key]=$v;
    }
    if (method_exists($node,'getFontStyle') && is_object($font=$node->getFontStyle())) {
        foreach (['isBold','isItalic','isStrikethrough','getUnderline','getSize','getColor','getName'] as $m) {
            $v=$font->$m();
            if ($v && $v!=='none') $out[$m]=$v;
        }
    }
    if (method_exists($node,'getTrackChange') && ($change=$node->getTrackChange())) {
        $out['change']=[$change->getChangeType(),$change->getAuthor()];
    }
    foreach (['Sections','Headers','Elements','Rows','Cells','Footers'] as $key) {
        $m='get'.$key;
        if (method_exists($node,$m) && ($items=$node->$m())) $out[$key]=array_values(array_map('readFacts',$items));
    }
    return $out;
}
