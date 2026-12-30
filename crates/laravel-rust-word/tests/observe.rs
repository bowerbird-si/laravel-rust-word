//! Batch conformance bridge. Reads only recipes prepared by conformance/compare.py.
use laravel_rust_word::{Atom, Chart, Document, Font, Paragraph, Series, Template};
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{self, BufRead},
};
fn s(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn a(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn paragraph(v: &V) -> io::Result<Paragraph> {
    let opt = &v["format"];
    let integer = |x: &V| x.as_i64().map(|n| n as i32);
    let mut p = Paragraph {
        object: if let Some(ext) = v["extension"].as_str() {
            Some(Box::new(laravel_rust_word::Object {
                extension: ext.into(),
                data: fs::read(s(&v["objectPath"]))?.into(),
                preview: laravel_rust_word::Picture::new(&fs::read(s(&v["preview"]))?, Default::default())?,
            }))
        } else {
            None
        },
        shape: if v["shape"].is_object() {
            let q = &v["shape"];
            let f = &q["frame"];
            let o = &q["outline"];
            Some(Box::new(laravel_rust_word::Shape {
                kind: s(&q["kind"]).into(),
                points: s(&q["points"]).into(),
                frame: laravel_rust_word::Frame {
                    width: f["width"].as_f64().unwrap_or_default(),
                    height: f["height"].as_f64().unwrap_or_default(),
                    left: f["marginLeft"].as_f64().unwrap_or_default(),
                    top: f["marginTop"].as_f64().unwrap_or_default(),
                    ..Default::default()
                },
                roundness: q["roundness"].as_u64().unwrap_or_default() as u16,
                fill: s(&q["fill"]).into(),
                shadow: s(&q["shadow"]).into(),
                offset: s(&q["offset"]).into(),
                extrusion: s(&q["extrusion"]).into(),
                extrusion_color: s(&q["extrusionColor"]).into(),
                connector: q["connector"] == true,
                outline: o.is_object().then(|| laravel_rust_word::Outline {
                    weight: o["weight"].as_f64().unwrap_or_default(),
                    color: s(&o["color"]).into(),
                    dash: s(&o["dash"]).into(),
                    line: s(&o["line"]).into(),
                    end_cap: s(&o["endCap"]).into(),
                    start_arrow: s(&o["startArrow"]).into(),
                    end_arrow: s(&o["endArrow"]).into(),
                }),
            }))
        } else {
            None
        },
        known_page: v["knownPage"].as_u64().unwrap_or_default() as u32,
        toc: v["toc"].as_object().map(|t| {
            Box::new(laravel_rust_word::Toc {
                font: Font {
                    size: t["font"]["size"].as_f64(),
                    bold: t["font"]["bold"].as_bool(),
                    ..Default::default()
                },
                min: t["min"].as_u64().unwrap_or(1) as u8,
                max: t["max"].as_u64().map(|n| n as u8),
                tab_pos: t["tabPos"].as_u64().unwrap_or_default() as u16,
                indent: t["indent"].as_u64().unwrap_or_default() as u16,
                tab_leader: s(&t["tabLeader"]).into(),
            })
        }),
        form: v["form"]
            .as_object()
            .map(|f| laravel_rust_word::FormField {
                kind: s(&f["kind"]).into(),
                name: s(&f["name"]).into(),
                default: f.get("default").map(s).unwrap_or_default().into(),
                value: f.get("value").map(s).unwrap_or_default().into(),
                entries: f
                    .get("entries")
                    .map(a)
                    .unwrap_or_default()
                    .iter()
                    .map(|x| s(x).into())
                    .collect(),
                labelled: f.get("labelled").and_then(V::as_bool).unwrap_or_default(),
            })
            .map(Box::new),
        control: v["control"]
            .as_object()
            .map(|c| laravel_rust_word::Control {
                kind: s(&c["kind"]).into(),
                alias: s(&c["alias"]).into(),
                tag: s(&c["tag"]).into(),
                value: s(&c["value"]).into(),
                choices: a(&c["choices"])
                    .iter()
                    .map(|x| (s(&x["value"]).into(), s(&x["label"]).into()))
                    .collect(),
            })
            .map(Box::new),
        ruby: v["ruby"]
            .as_object()
            .map(|q| laravel_rust_word::Ruby {
                base: s(&q["base"]).into(),
                annotation: s(&q["annotation"]).into(),
                alignment: s(&q["alignment"]).into(),
                language: s(&q["language"]).into(),
                size: q["size"].as_u64().unwrap_or_default() as u16,
                raise: q["raise"].as_u64().unwrap_or_default() as u16,
                base_size: q["baseSize"].as_u64().unwrap_or_default() as u16,
            })
            .map(Box::new),
        style: v["style"].as_str().map(String::from),
        bookmark: s(&v["bookmark"]).into(),
        instruction: v["instruction"].as_object().map(|_| {
            let f = &v["instruction"];
            Box::new(laravel_rust_word::Instruction {
                kind: s(&f["kind"]).into(),
                text: s(&f["text"]).into(),
                format: s(&f["format"]).into(),
                number_format: s(&f["numberFormat"]).into(),
                date_format: s(&f["dateFormat"]).into(),
                name: s(&f["name"]).into(),
                style: s(&f["style"]).into(),
                macro_name: s(&f["macro"]).into(),
                options: a(&f["options"]).iter().map(|v| s(v).into()).collect(),
            })
        }),
        preserve: s(&v["preserve"]).into(),
        text_box: if v["box"].is_object() {
            let f = &v["box"];
            let num = |key: &str| f[key].as_f64().unwrap_or_default();
            let frame = laravel_rust_word::Frame {
                width: num("width"),
                height: num("height"),
                left: num("marginLeft"),
                top: num("marginTop"),
                positioning: s(&f["positioning"]).into(),
                wrap: s(&f["wrappingStyle"]).into(),
                pixels: false,
                float: String::new(),
            };
            Some(Box::new(laravel_rust_word::TextBox {
                frame,
                border_color: s(&f["borderColor"]).into(),
                background: s(&f["bgColor"]).into(),
                border_size: f["borderSize"].as_u64().map(|n| n as u16),
                insets: f["insets"]
                    .as_array()
                    .map(|a| std::array::from_fn(|i| a[i].as_u64().unwrap_or_default() as u32)),
                content: a(&v["children"])
                    .iter()
                    .map(paragraph)
                    .collect::<io::Result<_>>()?,
            }))
        } else {
            None
        },
        list: v["list"]
            .as_object()
            .map(|_| {
                let l = &v["list"];
                laravel_rust_word::ListItem {
                    instance: 0,
                    name: s(&l["name"]).into(),
                    level: l["level"].as_u64().unwrap_or_default() as u8,
                    preset: l["preset"].as_u64().unwrap_or_default() as u8,
                }
            })
            .map(Box::new),
        picture: v["tile"]
            .as_str()
            .map(|file| {
                let f = &v["picture"];
                let num = |key: &str| f[key].as_f64().unwrap_or_default();
                let frame = laravel_rust_word::Frame {
                    width: num("width"),
                    height: num("height"),
                    left: num("marginLeft"),
                    top: num("marginTop"),
                    positioning: s(&f["positioning"]).into(),
                    wrap: s(&f["wrappingStyle"]).into(),
                    pixels: false,
                    float: String::new(),
                };
                let mut pic = laravel_rust_word::Picture::new(&fs::read(file)?, frame)?;
                pic.watermark = v["watermark"] == true;
                Ok::<_, io::Error>(pic)
            })
            .transpose()?
            .map(Box::new),
        heading: v["heading"].as_u64().map(|n| n as u8),
        page_break: v["pageBreak"] == true,
        text_break: v["textBreak"] == true,
        field: match s(&v["field"]) {
            "PAGE" => Some(laravel_rust_word::Field::Page),
            "NUMPAGES" => Some(laravel_rust_word::Field::Pages),
            "DATE" => Some(laravel_rust_word::Field::Date),
            "FILENAME" => Some(laravel_rust_word::Field::Filename),
            _ => None,
        },
        format: Box::new(laravel_rust_word::ParagraphFormat {
            alignment: s(&opt["alignment"]).into(),
            text_alignment: s(&opt["textAlignment"]).into(),
            keep_next: opt["keepNext"] == true,
            keep_lines: opt["keepLines"] == true,
            page_break_before: opt["pageBreakBefore"] == true,
            contextual_spacing: opt["contextualSpacing"] == true,
            suppress_auto_hyphens: opt["suppressAutoHyphens"] == true,
            bidi: opt["bidi"] == true,
            widow_control: opt["widowControl"].as_bool(),
            before: integer(&opt["before"]),
            after: integer(&opt["after"]),
            spacing: integer(&opt["spacing"]),
            line_height: opt["lineHeight"].as_f64(),
            line_rule: s(&opt["lineRule"]).into(),
            fill: s(&opt["fill"]).into(),
            border_bottom_color: s(&opt["borderBottomColor"]).into(),
            border_bottom_size: opt["borderBottomSize"].as_u64().unwrap_or_default() as u16,
            indentation: opt["indentation"].as_object().map(|_| {
                let val = |k: &str| integer(&opt["indentation"][k]).unwrap_or_default();
                laravel_rust_word::Indentation {
                    left: val("left"),
                    right: val("right"),
                    first_line: val("firstLine"),
                    hanging: val("hanging"),
                    first_line_chars: val("firstLineChars"),
                }
            }),
            tabs: a(&opt["tabs"])
                .iter()
                .map(|v| laravel_rust_word::TabStop {
                    kind: s(&v["type"]).into(),
                    leader: s(&v["leader"]).into(),
                    position: integer(&v["position"]).unwrap_or_default(),
                })
                .collect(),
        }),
        ..Paragraph::default()
    };
    if let Some(rows) = v["rows"].as_array() {
        p.table = Some(Box::new(laravel_rust_word::Table {
            format: v["tableStyle"].as_object().map(|_| {
                let f = &v["tableStyle"];
                let num = |key: &str| f[key].as_u64().map(|n| n as u32);
                laravel_rust_word::TableFormat {
                    name: s(&f["name"]).into(),
                    unit: s(&f["unit"]).into(),
                    width: num("width").unwrap_or_default(),
                    layout: s(&f["layout"]).into(),
                    alignment: s(&f["alignment"]).into(),
                    background: s(&f["bgColor"]).into(),
                    border_color: s(&f["borderColor"]).into(),
                    bidi_visual: f["bidiVisual"] == true,
                    cell_margin: num("cellMargin"),
                    cell_spacing: num("cellSpacing"),
                    inside_h: num("borderInsideHSize").map(|n| n as u16),
                    indent: f["indent"].as_object().map(|_| {
                        (
                            integer(&f["indent"]["value"]).unwrap_or_default(),
                            s(&f["indent"]["type"]).into(),
                        )
                    }),
                    position: f["position"].as_object().map(|_| {
                        let q = &f["position"];
                        laravel_rust_word::TablePosition {
                            horizontal: s(&q["horzAnchor"]).into(),
                            vertical: s(&q["vertAnchor"]).into(),
                            x: integer(&q["tblpX"]),
                            y: integer(&q["tblpY"]),
                        }
                    }),
                }
            }),
            row_formats: a(&v["rowStyles"])
                .iter()
                .map(|r| laravel_rust_word::RowFormat {
                    height: r["height"].as_u64().map(|n| n as u32),
                    header: r["tblHeader"] == true,
                    exact: r["exactHeight"] == true,
                    cant_split: r["cantSplit"] == true,
                })
                .collect(),
            border: v["border"].as_u64().map(|n| n as u16),
            rows: rows
                .iter()
                .map(|row| {
                    a(row)
                        .iter()
                        .map(|c| {
                            Ok::<_, io::Error>(laravel_rust_word::Cell {
                                percent: false,
                                format: {
                                    let f = &c["style"];
                                    let sides = ["Top", "Left", "Bottom", "Right"];
                                    let shade = &f["shading"];
                                    laravel_rust_word::CellFormat {
                                        vertical: s(&f["vAlign"]).into(),
                                        direction: s(&f["textDirection"]).into(),
                                        no_wrap: f["noWrap"].as_bool(),
                                        padding: sides
                                            .map(|k| f[format!("padding{k}")].as_u64().map(|n| n as u32)),
                                        borders: sides.map(|k| {
                                            f[format!("border{k}Size")]
                                                .as_u64()
                                                .map(|n| (n as u16, s(&f[format!("border{k}Color")]).into()))
                                        }),
                                        shading: if shade.is_object() || f["bgColor"].is_string() {
                                            Some(laravel_rust_word::Shading {
                                                fill: shade["fill"]
                                                    .as_str()
                                                    .unwrap_or_else(|| s(&f["bgColor"]))
                                                    .into(),
                                                pattern: s(&shade["pattern"]).into(),
                                                color: s(&shade["color"]).into(),
                                            })
                                        } else {
                                            None
                                        },
                                    }
                                },
                                width: c["width"].as_u64().unwrap_or_default() as u32,
                                span: c["span"].as_u64().unwrap_or_default() as u16,
                                merge: c["merge"].as_str().filter(|s| !s.is_empty()).map(String::from),
                                content: a(&c["content"])
                                    .iter()
                                    .map(paragraph)
                                    .collect::<io::Result<_>>()?,
                            })
                        })
                        .collect::<io::Result<Vec<_>>>()
                })
                .collect::<io::Result<_>>()?,
        }))
    }
    for item in a(&v["runs"]) {
        let f = &item[1];
        if let Some(target) = f["target"].as_str() {
            p.link(target, s(&item[0]), f["internal"] == true);
            if let Some(run) = p.runs.last_mut() {
                *run.font = Font {
                    style: f["style"].as_str().map(String::from),
                    bold: f["bold"].as_bool(),
                    italic: f["italic"].as_bool(),
                    name: f["name"].as_str().map(String::from),
                    colour: f["color"].as_str().map(String::from),
                    underline: f["underline"].as_str().map(String::from),
                    ..Font::default()
                };
            }
            continue;
        }
        if let Some(key) = f["annotation"].as_str() {
            let mut runs = Vec::new();
            for inner in a(&f["content"]) {
                runs.extend(paragraph(inner)?.runs);
            }
            if key == "CommentRange" {
                let i = f["index"].as_u64().unwrap_or_default() as usize;
                p.runs[i].comment = Some(Box::new(laravel_rust_word::Comment {
                    author: "Editor".into(),
                    initials: "E".into(),
                    span: f["span"].as_u64().unwrap_or(1) as usize,
                    runs,
                    ..Default::default()
                }));
            } else {
                p.push("", Font::default());
                if let Some(r) = p.runs.last_mut() {
                    r.note = Some(Box::new(laravel_rust_word::Note {
                        endnote: key == "Endnote",
                        runs,
                        style: None,
                    }));
                }
            }
            continue;
        }
        if let Some(op) = f["change"].as_str() {
            p.push(s(&item[0]), Font::default());
            if let Some(run) = p.runs.last_mut() {
                run.revision = Some(Box::new(laravel_rust_word::Revision {
                    author: "Editor".into(),
                    date: Some("2000-01-01T00:00:00Z".into()),
                    deleted: op == "DELETED",
                }));
            }
            continue;
        }
        if f["break"] == true {
            p.line_break();
            continue;
        }
        p.push_encoded(
            s(&item[0]),
            Font {
                style: f["style"].as_str().map(String::from),
                lang: s(&f["lang"]).into(),
                shading: if f["shading"].is_object() || f["bgColor"].is_string() {
                    let sh = &f["shading"];
                    Some(laravel_rust_word::Shading {
                        pattern: s(&sh["pattern"]).into(),
                        fill: sh["fill"].as_str().unwrap_or_else(|| s(&f["bgColor"])).into(),
                        color: s(&sh["color"]).into(),
                    })
                } else {
                    None
                },
                rtl: f["rtl"] == true,
                ltr: f["rtl"] == false,
                hidden: f["hidden"] == true,
                no_proof: f["noProof"] == true,
                scale: f["scale"].as_i64().unwrap_or_default() as i16,
                position: f["position"].as_i64().unwrap_or_default() as i16,
                kerning: f["kerning"].as_i64().unwrap_or_default() as i16,
                spacing: f["spacing"].as_i64().unwrap_or_default() as i16,
                vertical: if f["superScript"] == true {
                    Some("superscript".into())
                } else if f["subScript"] == true {
                    Some("subscript".into())
                } else {
                    None
                },
                small_caps: if f["allCaps"] == true {
                    Some(false)
                } else {
                    f["smallCaps"].as_bool()
                },
                all_caps: if f["smallCaps"] == true {
                    Some(false)
                } else {
                    f["allCaps"].as_bool()
                },
                double_strike: f["doubleStrikethrough"] == true,
                highlight: f["fgColor"].as_str().map(String::from),
                bold: f["bold"].as_bool(),
                italic: f["italic"].as_bool(),
                strike: f["strikethrough"].as_bool(),
                size: f["size"].as_f64(),
                colour: f["color"].as_str().map(String::from),
                name: f["name"].as_str().map(String::from),
                underline: f["underline"].as_str().map(String::from),
            },
            if f["preEscaped"] == true {
                laravel_rust_word::TextEncoding::PreEscapedXml
            } else {
                laravel_rust_word::TextEncoding::Literal
            },
        )?;
    }
    if let Some(k) = v["chart"][0].as_str() {
        let args = &v["chart"];
        let style = &args[3];
        let mut chart = Chart {
            kind: k.to_owned(),
            title: s(&style["title"]).into(),
            legend: if style["showLegend"] == true {
                s(&style["legendPosition"]).into()
            } else {
                String::new()
            },
            ..Chart::default()
        };
        chart.series.push(Series {
            name: s(&args[4]).into(),
            categories: a(&args[1])
                .iter()
                .map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string()))
                .collect(),
            values: a(&args[2]).iter().filter_map(V::as_f64).collect(),
        });
        chart.grid_y = style["showGridY"] == true;
        chart.show_axis_labels = style["showAxisLabels"] == true;
        chart.category_title = s(&style["categoryAxisTitle"]).into();
        chart.value_title = s(&style["valueAxisTitle"]).into();
        chart.three_d = style["3d"] == true;
        chart.colors = a(&style["colors"]).iter().map(|x| s(x).to_owned()).collect();
        chart.labels.percent = style["dataLabelOptions"]["showPercent"] == true;
        for more in a(&v["series"]) {
            chart.series.push(Series {
                name: s(&more[2]).into(),
                categories: a(&more[0])
                    .iter()
                    .map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string()))
                    .collect(),
                values: a(&more[1]).iter().filter_map(V::as_f64).collect(),
            });
        }
        p.chart = Some(Box::new(chart))
    }
    for atom in a(&v["formula"]) {
        let val = |i: usize| {
            atom[i]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| atom[i].to_string())
        };
        p.formula.push(match s(&atom[0]) {
            "fraction" => Atom::Fraction(val(1), val(2)),
            "power" => Atom::Power(val(1), val(2)),
            "num" => Atom::Number(val(1)),
            "op" => Atom::Operator(val(1)),
            _ => Atom::Identifier(val(1)),
        })
    }
    Ok(p)
}
fn counts(t: &Template) -> io::Result<V> {
    Ok(V::Array(
        t.variables()?.into_iter().map(|(k, n)| json!([k, n])).collect(),
    ))
}
fn observe(v: &V) -> io::Result<V> {
    if v["missingPicture"] == true && laravel_rust_word::Picture::new(&[], Default::default()).is_err() {
        return Ok(json!({"error":"InvalidImageException"}));
    }
    if v["helper"].is_array() {
        let h = &v["helper"];
        let args = &h[2];
        let val = &args[0];
        let text = s(val);
        let number = val.as_f64().unwrap_or_default();
        use laravel_rust_word::{control_escapes, decimal, drawing, html_rgb, unicode_controls, utf8};
        let result = match s(&h[1]) {
            "htmlToRGB" => json!(html_rgb(text)),
            "numberFormat" => json!(decimal(number, args[1].as_u64().unwrap_or_default() as u8)),
            "controlCharacterPHP2OOXML" => json!(control_escapes(text, false)),
            "controlCharacterOOXML2PHP" => json!(control_escapes(text, true)),
            "chr" => json!(char::from_u32(number as u32)),
            "toUnicode" => json!(unicode_controls(text)),
            "utf8ToUnicode" => json!(text.chars().map(u32::from).collect::<Vec<_>>()),
            "isUTF8" => json!(std::str::from_utf8(text.as_bytes()).is_ok()),
            "toUTF8" => json!(utf8(text.as_bytes())),
            "removeUnderscorePrefix" => json!(text.strip_prefix('_').unwrap_or(text)),
            method => json!(drawing(method, number).map(|n| (n * 1e6).round() / 1e6)),
        };
        return Ok(json!({"helper":result}));
    }
    let mut d = Document::default();
    let base = &v["base"];
    let defs = &mut d.defaults;
    defs.font_name = s(&base["FontName"]).into();
    defs.asian_font_name = s(&base["AsianFontName"]).into();
    defs.font_color = s(&base["FontColor"]).into();
    defs.font_size = base["FontSize"].as_f64().unwrap_or_default();
    defs.rtl = base["Rtl"].as_bool();
    defs.paper = s(&base["Paper"]).into();
    if v["normal"].is_object() {
        d.normal = Some(*paragraph(&json!({"format":v["normal"]}))?.format);
    }
    for reg in a(&v["named"]) {
        let mut style = laravel_rust_word::Style {
            name: s(&reg["name"]).into(),
            based_on: s(&reg["basedOn"]).into(),
            next: s(&reg["next"]).into(),
            heading: reg["heading"].as_u64().map(|n| n as u8),
            ..Default::default()
        };
        if reg["font"].is_object() {
            style.font = paragraph(&json!({"runs":[["",reg["font"]]]}))?
                .runs
                .into_iter()
                .next()
                .map(|r| r.font)
                .map(|f| *f);
        }
        if reg["paragraph"].is_object() {
            style.paragraph = Some(*paragraph(&json!({"format":reg["paragraph"]}))?.format);
        }
        if reg["table"].is_object() {
            style.table = paragraph(&json!({"rows":[],"tableStyle":reg["table"]}))?
                .table
                .and_then(|t| t.format);
            style.border = reg["border"].as_u64().map(|n| n as u16);
        }
        if reg["firstRow"].is_object() {
            style.first_row = Some(laravel_rust_word::Shading {
                fill: s(&reg["firstRow"]["fill"]).into(),
                ..Default::default()
            });
        }
        d.register_style(style);
    }

    let config = &v["config"];
    let set = &mut d.settings;
    d.editing = v["editing"].as_str().map(String::from);
    if let Some(opts) = v["protection"].as_object() {
        set.set_editing_password(
            opts.get("password").and_then(V::as_str).unwrap_or_default(),
            opts.get("salt").and_then(V::as_str).map(str::as_bytes),
            opts.get("spinCount").and_then(V::as_u64).unwrap_or_default() as u32,
        )?;
    }
    set.zoom = config["zoom"].as_u64().unwrap_or_default() as u16;
    set.zoom_mode = s(&config["zoomMode"]).into();
    set.compatibility = config["compatibility"].as_u64().unwrap_or_default() as u16;
    set.mirror_margins = config["mirrorMargins"].as_bool();
    set.auto_hyphenation = config["autoHyphenation"].as_bool();
    set.do_not_hyphenate_caps = config["doNotHyphenateCaps"].as_bool();
    set.hide_spelling_errors = config["hideSpellingErrors"] == true;
    set.hide_grammatical_errors = config["hideGrammaticalErrors"] == true;
    set.track_revisions = config["trackRevisions"] == true;
    set.do_not_track_moves = config["doNotTrackMoves"] == true;
    set.do_not_track_formatting = config["doNotTrackFormatting"] == true;
    set.even_and_odd_headers = config["evenAndOddHeaders"] == true;
    set.book_fold_printing = config["bookFoldPrinting"] == true;
    set.update_fields = config["updateFields"] == true;
    set.decimal_symbol = s(&config["decimalSymbol"]).into();
    set.list_separator = s(&config["listSeparator"]).into();
    set.hyphenation_zone = config["hyphenationZone"].as_u64().map(|n| n as u32);
    set.consecutive_hyphen_limit = config["consecutiveHyphenLimit"].as_u64().map(|n| n as u32);
    set.spelling = s(&config["spelling"]).into();
    set.grammar = s(&config["grammar"]).into();
    set.language = std::array::from_fn(|i| s(&config["language"][i]).into());
    let view = &config["view"];
    if view.is_object() {
        set.view = Some(laravel_rust_word::RevisionView {
            markup: view["markup"] == true,
            comments: view["comments"] == true,
            ins_del: view["insDel"] == true,
            formatting: view["formatting"] == true,
            ink_annotations: view["inkAnnotations"] == true,
        });
    }

    let f = &v["info"];
    let p = &mut d.properties;
    p.title = s(&f["title"]).into();
    p.creator = s(&f["creator"]).into();
    p.description = s(&f["description"]).into();
    p.subject = s(&f["subject"]).into();
    p.keywords = s(&f["keywords"]).into();
    p.category = s(&f["category"]).into();
    p.last_modified_by = s(&f["lastModifiedBy"]).into();
    p.company = s(&f["company"]).into();
    p.manager = s(&f["manager"]).into();
    for c in a(&v["custom"]) {
        use laravel_rust_word::Property;
        let val = &c[1];
        let property = if c[2] == "d" {
            Property::Date(val.as_i64().unwrap_or_default())
        } else if let Some(b) = val.as_bool() {
            Property::Bool(b)
        } else if let Some(n) = val.as_i64() {
            Property::Integer(n as i32)
        } else if let Some(n) = val.as_f64() {
            Property::Float(n)
        } else {
            Property::Text(s(val).into())
        };
        p.custom.push((s(&c[0]).into(), property));
    }
    for scheme in a(&v["numbering"]) {
        d.numbering.push(laravel_rust_word::Numbering {
            instances: 0,
            name: s(&scheme["name"]).into(),
            kind: s(&scheme["type"]).into(),
            levels: a(&scheme["levels"])
                .iter()
                .map(|l| {
                    let num = |key: &str| l[key].as_u64().unwrap_or_default() as u32;
                    laravel_rust_word::Level {
                        format: s(&l["format"]).into(),
                        text: s(&l["text"]).into(),
                        suffix: s(&l["suffix"]).into(),
                        font: s(&l["font"]).into(),
                        left: num("left"),
                        hanging: num("hanging"),
                        tab_pos: num("tabPos"),
                        start: l["start"].as_u64().map(|n| n as u32),
                    }
                })
                .collect(),
        });
    }
    for sec in a(&v["sections"]) {
        let p = d.section();
        let n = &v["note"];
        if n.is_object() {
            p.note_numbering = Some(laravel_rust_word::NoteNumbering {
                position: s(&n["pos"]).into(),
                format: n["numFmt"].as_str().map(String::from),
                start: n["numStart"].as_u64().map(|x| x as u16),
                restart: n["numRestart"].as_str().map(String::from),
            });
        }
        if let Some(variant) = v["storyVariant"].as_str() {
            p.set_story(false, variant, vec![])?;
        }
        p.paragraphs = a(&sec["body"]).iter().map(paragraph).collect::<io::Result<_>>()?;
        p.header = a(&sec["header"])
            .iter()
            .map(paragraph)
            .collect::<io::Result<_>>()?;
        p.footer = a(&sec["footer"])
            .iter()
            .map(paragraph)
            .collect::<io::Result<_>>()?;
        for (key, slot) in [
            ("firstHeader", &mut p.first_header),
            ("firstFooter", &mut p.first_footer),
            ("evenHeader", &mut p.even_header),
            ("evenFooter", &mut p.even_footer),
        ] {
            *slot = a(&sec[key]).iter().map(paragraph).collect::<io::Result<_>>()?;
        }
        let page = &sec["page"];
        if let Some(name) = page["paperSize"].as_str() {
            p.page.paper(name)?;
        }
        let val = |k: &str| page[k].as_u64().map(|n| n as u32);
        for (i, k) in ["marginTop", "marginRight", "marginBottom", "marginLeft"]
            .iter()
            .enumerate()
        {
            if let Some(n) = val(k) {
                p.page.margins[i] = n;
            }
        }
        p.page.gutter = val("gutter").unwrap_or_default();
        p.page.header_height = val("headerHeight").unwrap_or(720);
        p.page.footer_height = val("footerHeight").unwrap_or(720);
        p.page.gap = val("colsSpace").unwrap_or(720);
        p.page.width = val("pageSizeW").unwrap_or(p.page.width);
        p.page.height = val("pageSizeH").unwrap_or(p.page.height);
        p.page.break_type = s(&page["breakType"]).into();
        p.page.border_color = s(&page["borderColor"]).into();
        p.page.border_size = val("borderSize").map(|n| n as u16);
        let ln = &page["lineNumbering"];
        if ln.is_object() {
            let n = |key: &str| ln[key].as_u64().unwrap_or_default() as u32;
            p.page.line_numbering = Some(laravel_rust_word::LineNumbering {
                start: n("start"),
                increment: n("increment"),
                distance: n("distance"),
                restart: s(&ln["restart"]).into(),
            });
        }
        p.page.vertical = s(&page["vAlign"]).into();
        p.page.number_start = val("pageNumberingStart");
        if let Some(o) = page["orientation"].as_str() {
            p.page.orientation(o)?;
        }
        p.page.columns = page["colsNum"].as_u64().unwrap_or(1) as u16;
    }
    if let Some(html) = v["import"].as_str() {
        d = laravel_rust_word::HtmlImport {
            resolve: Some(&|src| {
                if src == "TILE" {
                    std::fs::read(s(&v["image"]))
                } else {
                    Err(io::Error::other("image unavailable"))
                }
            }),
            ..Default::default()
        }
        .read(html)?
    }
    let mut meta = json!({});
    let source = v["source"].as_str().map(fs::read).transpose()?;
    let data = if let (Some(bytes), false) = (&source, v["template"].is_array()) {
        bytes.clone()
    } else if let Some(b) = v["binary"].as_str() {
        fs::read(b)?
    } else if let Some(text) = v["input"].as_str() {
        text.as_bytes().to_vec()
    } else if v["template"].is_array() {
        let data = match source {
            Some(bytes) => bytes,
            None => d.docx()?,
        };
        let mut t = Template::open(&data)?;
        if v["check"] == true {
            t.replace_xml_block("checkbox","p",r#"<w:p xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="0"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>${flag}</w:t></w:r></w:sdtContent></w:sdt></w:p>"#)?;
        }
        if v["delimiters"].is_array() {
            t.delimiters(s(&v["delimiters"][0]), s(&v["delimiters"][1]))?
        }
        meta["before"] = counts(&t)?;
        for op in a(&v["template"]) {
            let key = s(&op[1]);
            match s(&op[0]) {
                "setCheckbox" => t.set_checkbox(key, op[2] == true)?,
                "setValue" => t.set_value(key, s(&op[2]), op[3].as_i64().unwrap_or(-1))?,
                "cloneRowAndSetValues" => {
                    let rows: Vec<Vec<_>> = a(&op[2])
                        .iter()
                        .map(|m| {
                            m.as_object()
                                .into_iter()
                                .flatten()
                                .map(|(k, v)| (k.as_str(), s(v)))
                                .collect()
                        })
                        .collect();
                    t.fill_rows(key, &rows.iter().map(Vec::as_slice).collect::<Vec<_>>())?
                }
                "cloneRow" => t.clone_row(key, op[2].as_u64().unwrap_or(1) as usize)?,
                "deleteRow" => t.delete_row(key)?,
                "setUpdateFields" => t.set_update_fields(op[1] == true)?,
                "setComplexValue" => t.set_rich(
                    key,
                    s(&op[2]),
                    Font {
                        bold: Some(true),
                        ..Font::default()
                    },
                )?,
                "setComplexBlock" => t.set_table(
                    key,
                    &laravel_rust_word::Table {
                        rows: vec![vec![laravel_rust_word::Cell::text(1200, s(&op[2]))]],
                        ..laravel_rust_word::Table::default()
                    },
                )?,
                "setChart" => t.set_chart(
                    key,
                    &Chart {
                        kind: s(&op[2]).into(),
                        series: vec![Series {
                            name: String::new(),
                            categories: vec!["A".into(), "B".into()],
                            values: vec![3., 7.],
                        }],
                        ..Chart::default()
                    },
                )?,
                "setImageValue" => {
                    let opts = &op[2];
                    let dimension = |k: &str| {
                        opts.get(k)
                            .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
                    };
                    t.set_image(
                        key,
                        laravel_rust_word::ImageOptions {
                            width: dimension("width"),
                            height: dimension("height"),
                            ratio: opts["ratio"].as_bool(),
                            limit: None,
                        },
                        || fs::read(s(&v["image"])),
                    )?
                }
                "cloneBlock" => {
                    if op[3] != false && op[4] != true && op[5].is_array() {
                        let rows: Vec<Vec<_>> = a(&op[5])
                            .iter()
                            .map(|m| {
                                m.as_object()
                                    .into_iter()
                                    .flatten()
                                    .map(|(k, v)| (k.as_str(), s(v)))
                                    .collect()
                            })
                            .collect();
                        t.fill_block(key, &rows.iter().map(Vec::as_slice).collect::<Vec<_>>())?
                    } else if op[3] != false {
                        t.clone_block(key, op[2].as_u64().unwrap_or(1) as usize, op[4] == true)?;
                    }
                }
                "replaceXmlBlock" => t.replace_xml_block(key, s(&op[3]), s(&op[2]))?,
                "replaceBlock" => t.replace_block_xml(key, s(&op[2]))?,
                "deleteBlock" => {
                    t.clone_block(key, 0, false)?;
                }
                "applyXslStyleSheet" => t.transform_stories(|xml| {
                    use std::{
                        io::Write,
                        process::{Command, Stdio},
                    };
                    let python = std::env::var("WORD_XSLT_PYTHON").unwrap_or_else(|_| "python3".into());
                    let adapter = std::env::var("WORD_XSLT_ADAPTER").map_err(io::Error::other)?;
                    let mut child = Command::new(python)
                        .args([adapter.as_str(), key])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn()?;
                    child
                        .stdin
                        .take()
                        .ok_or_else(|| io::Error::other("no stdin"))?
                        .write_all(xml.as_bytes())?;
                    let out = child.wait_with_output()?;
                    if !out.status.success() {
                        return Err(io::Error::other("XSLT adapter failed"));
                    }
                    String::from_utf8(out.stdout).map_err(io::Error::other)
                })?,
                _ => return Ok(json!({"unsupported":true})),
            }
        }
        meta["after"] = counts(&t)?;
        t.save()?
    } else {
        let writer = laravel_rust_word::Writer {
            html: laravel_rust_word::HtmlOptions {
                generic_font: s(&v["writer"]["defaultGenericFont"]).into(),
                white_space: s(&v["writer"]["defaultWhiteSpace"]).into(),
                ..Default::default()
            },
            format: s(&v["format"]).parse()?,
            use_disk_caching: v["writer"]["useDiskCaching"] == true,
            directory: None,
            limits: Default::default(),
        };
        let mut bytes = Vec::new();
        writer.write(&d, &mut bytes)?;
        bytes
    };
    if v["extract"] == true {
        return Ok(json!({"extract":Document::extract_variables(&data)?}));
    }
    if !s(&v["read"]).is_empty() {
        let result = if v["read"] == "Word2007" {
            laravel_rust_word::ReadOptions {
                skip_images: v["reader"]["imageLoading"] == false,
                ..Default::default()
            }
            .read_docx(&data)
        } else {
            s(&v["read"])
                .parse::<laravel_rust_word::Format>()?
                .read(data.as_slice())
        };
        let Ok(doc) = result else {
            return Ok(json!({"error":"Exception"}));
        };
        if v["inspect"].is_array() {
            let zoom = if v["read"] == "Word2007" {
                json!(doc.settings.zoom.to_string())
            } else {
                json!(100)
            };
            meta["inspect"] = json!({"Settings.Zoom":zoom,"DocInfo.Title":doc.properties.title,"DocInfo.Creator":doc.properties.creator,"DocInfo.Subject":doc.properties.subject});
        }
        if v["read"] == "Word2007" || v["read"] == "HTML" || v["read"] == "ODText" || v["read"] == "RTF" {
            meta["structure"] = json!(observed_sections(&doc));
            return Ok(meta);
        }
        meta["read"] = json!(
            doc.sections
                .iter()
                .map(|s| s
                    .paragraphs
                    .iter()
                    .map(|p| p
                        .runs
                        .iter()
                        .map(|r| json!([r.text, r.font.bold, r.font.italic, r.font.size, r.font.colour]))
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    } else {
        fs::write(s(&v["out"]), data)?
    }
    Ok(meta)
}
#[test]
#[ignore = "run via conformance/compare.py"]
fn batch() -> Result<(), Box<dyn std::error::Error>> {
    let file = fs::File::open(std::env::var("WORD_RECIPES")?)?;
    for line in io::BufReader::new(file).lines() {
        let v: V = serde_json::from_str(&line?)?;
        let output=observe(&v).unwrap_or_else(|e|json!({"error":if e.to_string()=="inline checkbox"{"BadMethodCallException"}else if e.to_string()=="invalid line height"{"InvalidStyleException"}else if e.to_string()=="invalid object"{"InvalidObjectException"}else if matches!(e.to_string().as_str(),"invalid shape"|"invalid orientation"|"invalid vertical alignment"|"unknown paper size"|"invalid language"|"invalid control"|"invalid instruction"|"invalid shading pattern"|"invalid zoom"|"invalid editing mode"|"missing chart data"|"invalid protection options"){"InvalidArgumentException"}else if matches!(e.to_string().as_str(),"unknown format"|"read-only format"|"no matching table row"|"no enclosing table"|"invalid story type"){"Exception"}else if e.kind()==io::ErrorKind::Unsupported{"NotImplementedException"}else{"native"}}));
        println!("OBS {output}");
    }
    Ok(())
}
fn observed_runs(runs: &[laravel_rust_word::Run]) -> Vec<V> {
    runs.iter()
        .map(|r| {
            let f = &r.font;
            let link = r.link.as_ref().map(|l| &l.target);
            let edit = r
                .revision
                .as_ref()
                .map(|v| json!([if v.deleted { "DELETED" } else { "INSERTED" }, v.author]));
            let note = r.note.as_ref().map(|v| {
                json!([
                    if v.endnote { "Endnote" } else { "Footnote" },
                    observed_runs(&v.runs)
                ])
            });
            json!([
                r.text,
                f.bold,
                f.italic,
                f.size,
                f.colour,
                r.line_break,
                link,
                edit,
                note,
                f.strike
            ])
        })
        .collect()
}
fn observed_blocks(ps: &[Paragraph]) -> Vec<V> {
    ps.iter().map(|p|{
 let rows=p.table.as_ref().map(|t|t.rows.iter().map(|r|r.iter().map(|c|json!([c.width,observed_blocks(&c.content)])).collect::<Vec<_>>()).collect::<Vec<_>>());
 let level=p.list.as_ref().map(|l|l.level);
 let ruby=p.ruby.as_ref().map(|r|json!([r.base,r.annotation]));
 let inner=p.text_box.as_ref().map(|b|observed_blocks(&b.content));
 let atoms=p.formula.iter().map(|a|match a{Atom::Fraction(n,d)=>json!(["fraction",n,d]),Atom::Identifier(s)=>json!(["id",s,""]),Atom::Operator(s)=>json!(["op",s,""]),Atom::Number(s)=>json!(["num",s,""]),Atom::Power(n,d)=>json!(["power",n,d])}).collect::<Vec<_>>();
 json!({"plain":p.plain_text,"runs":observed_runs(&p.runs),"rows":rows,"page":p.page_break,"level":level,"heading":p.heading,"picture":p.picture.is_some(),"skipped":p.skipped_image,"ruby":ruby,"field":p.preserve,"odfield":p.field.is_some(),"math":atoms,"box":inner})
 }).collect()
}
fn observed_sections(d: &Document) -> Vec<V> {
    d.sections.iter().map(|s|json!({"body":observed_blocks(&s.paragraphs),"header":observed_blocks(&s.header),"footer":observed_blocks(&s.footer),"firstHeader":observed_blocks(&s.first_header),"firstFooter":observed_blocks(&s.first_footer),"evenHeader":observed_blocks(&s.even_header),"evenFooter":observed_blocks(&s.even_footer)})).collect()
}
