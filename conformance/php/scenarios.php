<?php
use PhpOffice\PhpWord\{PhpWord, Settings, IOFactory, TemplateProcessor, Element, ComplexType, Metadata, Style};
use PhpOffice\PhpWord\Shared\{Converter, Html};
use PhpOffice\Math\Math;
use PhpOffice\Math\Element as M;

// Trusted test recipes only. No user uploads.
function options($target, $props) {
    foreach ($props as $key=>$v) $target->{'set'.$key}($v);
    return $target;
}

function contents($parent, $nodes, $doc, $dir) {
    foreach ($nodes as $node) {
        [$kind,$args,$children,$props]=array_pad($node,4,[]);
        switch ($kind) {
            case 'Table':
                if (isset($args[0]['indent'])) $args[0]['indent']=new ComplexType\TblWidth(...array_values($args[0]['indent']));
                break;
            case 'Text':
                if (isset($args[2]['tabs'])) {
                    foreach ($args[2]['tabs'] as &$tab) $tab=new Style\Tab($tab['type'],$tab['position'],$tab['leader']);
                    unset($tab);
                }
                break;
            case 'Import':
                $args[0]=str_replace("TILE","$dir/tile.png",$args[0]);
                Html::addHtml($parent,...$args);
                continue 2;
            case 'Remove':
                $parent->removeElement(...$args);
                continue 2;
            case 'CommentRange':
                $comment=new Element\Comment('Editor',new DateTime('@946684800'),'E');
                $doc->addComment($comment);
                $comment->addText($args[0]);
                $parent->getElement($args[1])->setCommentRangeStart($comment);
                $parent->getElement($args[2])->setCommentRangeEnd($comment);
                continue 2;
            case 'Change':
                $parent->addText($args[0])->setChangeInfo($args[1],'Editor',new DateTime('@946684800'));
                continue 2;
            case 'Formula':
                $m=new Math();
                foreach ($args as $x) $m->add(match ($x[0]) {
                    'id'=>new M\Identifier($x[1]),'op'=>new M\Operator($x[1]),'num'=>new M\Numeric($x[1]),
                    'power'=>new M\Superscript(new M\Identifier($x[1]),new M\Numeric($x[2])),
                    'fraction'=>new M\Fraction(new M\Numeric($x[1]),new M\Numeric($x[2]))
                });
                $args=[$m];
                break;
            case 'Ruby':
                $base=new Element\TextRun();
                $base->addText($args[0]);
                $rt=new Element\TextRun();
                $rt->addText($args[1]);
                $args=[$base,$rt,options(new ComplexType\RubyProperties(),$args[2]??[])];
                break;
            case 'Image': case 'Watermark':
                $args[0]=match ($args[0]) {
                    'bytes'=>file_get_contents("$dir/tile.png"),'missing'=>"$dir/missing.png",default=>"$dir/tile.png"
                };
                break;
            case 'OLEObject':
                $args[0]=$args[0]==='doc' ? __DIR__.'/../cases/ink.doc' : "$dir/bad.xyz";
                break;
        }
        $made=$parent->{'add'.$kind}(...$args);
        if ($kind==='Chart') {
            foreach ($children as $series) $made->addSeries(...$series);
        } elseif ($children) contents($made,$children,$doc,$dir);
        options($made,$props);
    }
}

function templateFacts($c,$file,$dir) {
    if (isset($c['check'])) {
        $z=new ZipArchive();
        $z->open($file);
        $xml=$z->getFromName('word/document.xml');
        $control='<w:sdt xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:sdtPr><w14:checkbox><w14:checked w14:val="0"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>$'.'{flag}</w:t></w:r></w:sdtContent></w:sdt>';
        $z->addFromString('word/document.xml',str_replace('<w:body>','<w:body><w:p>'.$control.'</w:p>',$xml));
        $z->close();
    }
    $t=new TemplateProcessor($file);
    $t->setMacroChars(...($c['delimiters']??['$'.'{','}']));
    $before=$t->getVariableCount();
    foreach ($c['template'] as $step) {
        $op=array_shift($step);
        switch ($op) {
            case 'setComplexValue':
                $r=new Element\TextRun();
                $r->addText($step[1],['bold'=>true]);
                $step[1]=$r;
                break;
            case 'setComplexBlock':
                $table=new Element\Table();
                $table->addRow()->addCell(1200)->addText($step[1]);
                $step[1]=$table;
                break;
            case 'setChart': $step[1]=new Element\Chart($step[1],['A','B'],[3,7]); break;
            case 'setImageValue':
                $image=['path'=>"$dir/tile.png"]+$step[1];
                $step[1]=!empty($c['lazy']) ? fn()=>$image : $image;
                break;
            case 'applyXslStyleSheet':
                $step[0]=xmlDoc($step[0]);
                break;
        }
        $t->$op(...$step);
    }
    $out=['before'=>$before,'after'=>$t->getVariableCount()];
    $t->setMacroChars('$'.'{','}');
    $t->saveAs("$dir/result.docx");
    return $out+['parts'=>packageFacts("$dir/result.docx",$c)];
}

function scenario($c,$dir) {
    if (isset($c['helper'])) {
        [$type,$op,$params]=$c['helper'];
        $class=match ($type) {
            'Text'=>PhpOffice\PhpWord\Shared\Text::class,
            'Drawing'=>PhpOffice\PhpWord\Shared\Drawing::class,
        };
        $v=$class::$op(...$params);
        return is_float($v)?round($v,6):$v;
    }
    if (isset($c['convert'])) {
        [$method,$value]=$c['convert'];
        $v=Converter::$method($value);
        return is_float($v)?round($v,6):$v;
    }
    $doc=new PhpWord();
    foreach (($c['defaults']??[])+['DefaultFontName'=>'Arial','DefaultAsianFontName'=>'Arial','DefaultFontColor'=>'000000','DefaultFontSize'=>10,'DefaultPaper'=>'A4','OutputEscapingEnabled'=>true,'MeasurementUnit'=>'twip'] as $key=>$v) {
        $m='set'.$key;
        Settings::$m($v);
    }
    Settings::setTempDir($dir);
    $im=imagecreatetruecolor(6,3);
    imagefill($im,0,0,imagecolorallocate($im,40,120,190));
    imagepng($im,"$dir/tile.png");
    $info=options($doc->getDocInfo(),$c['info']??[]);
    foreach ($c['custom']??[] as $args) $info->setCustomProperty(...$args);
    $settings=options($doc->getSettings(),$c['settings']??[]);
    if (isset($c['compat'])) $doc->getCompatibility()->setOoxmlVersion($c['compat']);
    if (isset($c['lang'])) $settings->setThemeFontLang(new Style\Language(...$c['lang']));
    if (isset($c['protection'])) $settings->setDocumentProtection(options(new Metadata\Protection(),$c['protection']));
    if (isset($c['proof'])) $settings->setProofState(options(new ComplexType\ProofState(),$c['proof']));
    if (isset($c['view'])) $settings->setRevisionView(options(new ComplexType\TrackChangesView(),$c['view']));
    foreach ($c['register']??[] as $entry) {
        $method=array_shift($entry);
        $doc->$method(...$entry);
    }
    contents($doc,$c['nodes']??[],$doc,$dir);
    if (isset($c['note'])) $doc->getSection(0)->setFootnoteProperties(options(new ComplexType\FootnoteProperties(),$c['note']));
    if (!empty($c['reverse'])) $doc->sortSections(fn($a,$b)=>$b->getSectionId()<=>$a->getSectionId());
    $file="$dir/source";
    $format=$c['format']??'Word2007';
    if (isset($c['input'])) file_put_contents($file,$c['input']);
    elseif (isset($c['binary'])) copy(__DIR__.'/../cases/'.basename($c['binary']),$file);
    else {
        $writer=options(IOFactory::createWriter($doc,$format),$c['writer']??[]);
        $writer->save($file);
    }
    if (isset($c['body'])) {
        $zip=new ZipArchive();
        $zip->open($file);
        $odt=$format==='ODText';
        $name=$odt?'content.xml':'word/document.xml';
        $tag=$odt?'office:text':'w:body';
        $xml=$zip->getFromName($name);
        $start=strpos($xml,'<'.$tag.'>')+strlen($tag)+2;
        $tail=strpos($xml,'</'.$tag.'>');
        if (!$tail || $tail<$start) throw new LogicException('no body');
        $zip->addFromString($name,substr($xml,0,$start).$c['body'].substr($xml,$tail));
        $zip->close();
    }
    if (isset($c['template'])) return templateFacts($c,$file,$dir);
    if (isset($c['extract'])) return IOFactory::extractVariables($file);
    if (isset($c['read'])) {
        $r=options(IOFactory::createReader($c['read']),$c['reader']??[]);
        $loaded=$r->load($file);
        $facts=readFacts($loaded);
        foreach ($c['inspect']??[] as $name) {
            [$obj,$key]=explode('.',$name);
            $facts[$name]=$loaded->{'get'.$obj}()->{'get'.$key}();
        }
        return $facts;
    }
    if ($format==='HTML') {
        $html=new DOMDocument();
        $html->loadHTML(file_get_contents($file),LIBXML_NONET);
        return tree($html->getElementsByTagName('body')->item(0),[],true);
    }
    if ($format==='RTF') {
        $body=strstr(file_get_contents($file),'\sectd');
        preg_match_all('~\\\\[a-zA-Z]+-?[0-9]* ?|\\\\.|[{}]|[^{}\\\\\r\n]+~u',$body,$matches);
        return [$writer->getFontTable(),$writer->getColorTable(),array_map(fn($v)=>preg_match('/^[a-f0-9]{80,}$/iD',$v)?'image':(str_starts_with($v,'\\')?rtrim($v):$v),$matches[0])];
    }
    return packageFacts($file,$c);
}
