//! Built-in sample documents and templates (original text, generated in code).
//! EestiWord's showcase sample is in Estonian.

use std::sync::Arc;
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::{Align, Border, BorderStyle, Borders, CharProps, NumRef, Rgb, TabAlign, TabLeader, TabStop, TextColor};
use wordcraft_doc::{Block, Document, ListKind, Paragraph, PartKind, Table, para_block};

fn para(text: &str) -> Paragraph {
    Paragraph::with_text(text, CharProps::default())
}

fn styled(text: &str, style: &str) -> Paragraph {
    para(text).styled(style)
}

/// Append text with formatting to a paragraph.
fn add(p: &mut Paragraph, text: &str, props: CharProps) {
    let at = p.len();
    let _ = p.insert_text(at, text, &props);
}

fn bold() -> CharProps {
    CharProps { bold: Some(true), ..Default::default() }
}
fn italic() -> CharProps {
    CharProps { italic: Some(true), ..Default::default() }
}

/// Title of [`sample_document`], used to recognise the showcase sample after it opens.
pub const SAMPLE_TITLE: &str = "Avatud stuudio käsiraamat";

/// The showcase document: a short studio handbook with headings, lists, a table, a quote,
/// a footer with page numbers.
pub fn sample_document() -> Document {
    let mut d = Document::new();
    d.core.title = SAMPLE_TITLE.into();
    d.core.creator = "EestiWord".into();
    Arc::make_mut(&mut d.styles).default_chr.lang = Some("et-EE".into());
    let mut b: Vec<Block> = Vec::new();
    b.push(Block::Para(styled("Avatud stuudio käsiraamat", "Title")));
    b.push(Block::Para(styled("Kuidas väike tegijate kogukond jagab ruumi, tööriistu ja aega", "Subtitle")));
    let mut intro = para("Igal neljapäeva õhtul täitub Lepiku tänava vana trükikoda inimestega, kes midagi teevad. ");
    add(&mut intro, "Maalijad", bold());
    add(&mut intro, " seavad end sisse põhjapoolsete akende juurde, ", CharProps::default());
    add(&mut intro, "kõrgtrüki", italic());
    add(
        &mut intro,
        " püsikülastajad võtavad tagumise toa ja keegi toob alati leiba. See käsiraamat kogub kokku, mida oleme õppinud ühise stuudio pidamisest: rutiinid, mis hoiavad selle meeldivana, tööriistad, mida jagame, ja väikesed kokkulepped, mis lasevad kolmekümnel võõral saada meeskonnaks.",
        CharProps::default(),
    );
    b.push(Block::Para(intro));
    b.push(Block::Para(styled("Miks jagada stuudiot?", "Heading1")));
    b.push(Block::Para(para("Üür on ilmselge põhjus, kuid mitte kõige parem. Ühine ruum paneb su töö kõrvuti tööga, mida sa muidu poleks näinud. Keraamik seletab glasuurikeemiat koomiksikunstnikule; fotograaf laenab kangru teljed natüürmordi jaoks. Just see omavaheline jutt ongi mõte.")));
    let mut quote = styled("Stuudio on koht, kus lõpetamata asjad on teretulnud.", "Quote");
    quote.props.space_before = Some(12.0);
    b.push(Block::Para(quote));
    b.push(Block::Para(styled("Milles me kokku lepime", "Heading2")));
    let mut num = (*d.numbering).clone();
    let bullets = num.add_list(ListKind::Bullet);
    let steps = num.add_list(ListKind::Numbered);
    d.numbering = Arc::new(num);
    for (lead, rest) in [
        ("Korista töö käigus. ", "Jäta laud selliseks, nagu sa ise tahaksid selle leida."),
        ("Märgista, mis on sinu oma. ", "Märgistamata tarvikud ühisel riiulil on kõigile vabad."),
        ("Küsi enne laenamist. ", "Ka riiulilt võttes aitab lühike märge kõigil järge pidada."),
        ("Vaiksed tunnid ", "on tööpäeva hommikuti kell 9–11."),
    ] {
        let mut p = Paragraph::new().styled("ListParagraph");
        add(&mut p, lead, bold());
        add(&mut p, rest, CharProps::default());
        p.props.numbering = Some(NumRef { num: bullets, level: 0 });
        b.push(Block::Para(p));
    }
    b.push(Block::Para(styled("Ühised seadmed", "Heading2")));
    b.push(Block::Para(para("Allolev tabel loetleb, mida liikmeskond ühiselt omab ja kes hoiab iga eset töökorras.")));
    let rows = [
        ["Seade", "Asukoht", "Hoidja", "Broneerimine"],
        ["Söövituspress", "Tagumine tuba", "Mara O.", "Registreerimisleht"],
        ["Ahi (koonus 10)", "Õuekuur", "Theo P.", "48 tundi ette"],
        ["Suureformaadiline printer", "Kontor", "Ines R.", "Kalender"],
        ["Valguslaud", "Põhjaaknad", "Igaüks", "Kes ees, see mees"],
    ];
    let mut t = Table::new(rows.len(), 4, 468.0);
    t.props.style = Some("GridTable4AccentBlue".into());
    for (r, row) in rows.iter().enumerate() {
        for (c, txt) in row.iter().enumerate() {
            if let Some(cell) = t.rows.get_mut(r).and_then(|x| x.cells.get_mut(c)) {
                cell.blocks = vec![para_block(para(txt))];
            }
        }
    }
    if let Some(r) = t.rows.first_mut() {
        r.props.header = true;
    }
    b.push(Block::Table(t));
    b.push(Block::Para(styled("Stuudio avamine", "Heading2")));
    for s in [
        "Lülita ukse juures sisse pealüliti.",
        "Ava mõlemad katuseaknad, kui ei saja.",
        "Pane veekeetja tööle. See samm ei ole vabatahtlik.",
        "Vaata ahju ja pressi broneerimislehte.",
    ] {
        let mut p = para(s).styled("ListParagraph");
        p.props.numbering = Some(NumRef { num: steps, level: 0 });
        b.push(Block::Para(p));
    }
    b.push(Block::Para(styled("Liikmesus", "Heading1")));
    let mut m = para("Liikmesus on ");
    add(&mut m, "maksa nii palju kui saad", CharProps { bold: Some(true), color: Some(TextColor::Rgb(Rgb(0x15, 0x60, 0x82))), ..Default::default() });
    add(
        &mut m,
        ", ja seda vaadatakse üle igal hooajal. Uued liikmed käivad esimesel kahel korral kaasas mõne püsikülastajaga ja igaüks teeb kuus ühe koristuskorra. Kui sa pole varem midagi teinud, oled just see, keda me lootsime näha.",
        CharProps::default(),
    );
    b.push(Block::Para(m));
    let mut h = para("Küsimused lähevad vastuvõtulauale või kraanikausi kõrval olevale teadetetahvlile. ");
    add(
        &mut h,
        "Vaata kogukonna tahvlit",
        CharProps { style: Some("Hyperlink".into()), link: Some("https://github.com/tan-silliksaar/EestiWord".into()), ..Default::default() },
    );
    add(&mut h, " ürituste jaoks.", CharProps::default());
    b.push(Block::Para(h));
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    // Footer: centred page number.
    let mut f = Paragraph::new().styled("Footer");
    f.props.align = Some(Align::Center);
    let _ = f.insert_object(
        0,
        InlineObject::Field { instr: "PAGE".into(), result: "1".into(), locked: false, dirty: false, code: false, form: String::new() },
        &CharProps::default(),
    );
    let fid = d.add_part(PartKind::Footer, vec![para_block(f)]);
    d.last_section.footers.default = Some(fid);
    let mut hd = styled("Avatud stuudio käsiraamat\t\tKevadväljaanne", "Header");
    hd.props.borders = Some(Borders {
        bottom: Some(Border { style: BorderStyle::Single, width: 0.5, color: Some(Rgb(0xBF, 0xBF, 0xBF)), space: 4.0 }),
        ..Default::default()
    });
    let hid = d.add_part(PartKind::Header, vec![para_block(hd)]);
    d.last_section.headers.default = Some(hid);
    d
}

/// A block-style letter.
pub fn letter() -> Document {
    let mut d = Document::new();
    let lines: Vec<Paragraph> = vec![
        styled("Your Name", "Title"),
        para("123 Your Street · City, ST 00000 · you@example.com"),
        para(""),
        para(&crate::cmd::insert::format_date("MMMM d, yyyy")),
        para(""),
        para("Recipient Name"),
        para("Title, Company"),
        para("Street Address"),
        para(""),
        para("Dear Recipient,"),
        para(
            "Start with a sentence that says why you are writing. Keep paragraphs short and specific, and close with what you would like to happen next.",
        ),
        para("Thank you for your time."),
        para("Sincerely,"),
        para(""),
        para("Your Name"),
    ];
    d.body = lines.into_iter().map(para_block).collect();
    d
}

/// A one-page résumé.
pub fn resume() -> Document {
    let mut d = Document::new();
    let mut b: Vec<Block> =
        vec![Block::Para(styled("Alex Rivera", "Title")), Block::Para(para("Illustrator · alex@example.com · portfolio.example.com"))];
    for (head, items) in [
        ("Experience", vec![("Lead Illustrator, Harbor Books", "2021 – present"), ("Freelance Illustrator", "2016 – 2021")]),
        ("Education", vec![("BFA Illustration, Coastal College of Art", "2016")]),
        ("Skills", vec![("Ink, gouache, digital painting, book layout, lettering", "")]),
    ] {
        b.push(Block::Para(styled(head, "Heading1")));
        for (what, when) in items {
            let mut p = para(what);
            p.props.tabs = Some(vec![TabStop { pos: 468.0, align: TabAlign::Right, leader: TabLeader::None }]);
            if !when.is_empty() {
                add(&mut p, &format!("\t{when}"), italic());
            }
            b.push(Block::Para(p));
        }
    }
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    d
}

/// A report with a cover heading and sections.
pub fn report() -> Document {
    let mut d = Document::new();
    let b: Vec<Block> = vec![
        Block::Para(styled("Report Title", "Title")),
        Block::Para(styled("Subtitle or date", "Subtitle")),
        Block::Para(styled("Summary", "Heading1")),
        Block::Para(para("Summarise the findings in two or three sentences.")),
        Block::Para(styled("Background", "Heading1")),
        Block::Para(para("Describe the context and the question the report answers.")),
        Block::Para(styled("Findings", "Heading1")),
        Block::Para(styled("First finding", "Heading2")),
        Block::Para(para("Explain the evidence.")),
        Block::Para(styled("Recommendations", "Heading1")),
        Block::Para(para("List what should happen next.")),
    ];
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_valid() {
        assert!(sample_document().word_count() > 5);
        assert!(sample_document().plain_text(wordcraft_doc::StoryRef::Body).contains("Avatud stuudio käsiraamat"));
        for d in [sample_document(), letter(), resume(), report()] {
            assert!(d.word_count() > 5);
            let l = wordcraft_layout::layout(&d, &mut wordcraft_layout::LayoutCache::new(), &Default::default());
            assert!(!l.pages.is_empty());
        }
    }
}
