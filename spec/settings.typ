#let course-code = "CSE 590"
#let course-name = "Advanced Programming Language"
#let title = "NetPacKAT Specification"
#let names = ("Matthew Song", "Theo Ma")

#let todo() = text(fill: red)[TODO]

#let h1(title) = heading(
  level: 1,
  numbering: "I.",
  title,
)

#let h2(title) = heading(
  level: 2,
  numbering: (section, item) => numbering("a.", item),
  title,
)

#let h3(title) = heading(
  level: 3,
  numbering: (section, item, subitem) => numbering("i.", subitem),
  title,
)

#let h4(title) = heading(
  level: 4,
  numbering: (..args) => "•",
  title,
)

#let setup(body) = {
  set document(
    title: course-code + " — " + title,
    author: names,
  )

  set page(
    paper: "us-letter",
    margin: 0.5in,
    numbering: "1",
  )

  set text(font: "Libertinus Serif", size: 11pt, lang: "en")
  set par(leading: 0.65em)
  set heading(numbering: none)
  set math.equation(numbering: none)

  show heading.where(level: 1): set text(size: 15pt)
  show heading.where(level: 2): set text(size: 13pt)
  show heading.where(level: 3): set text(size: 12pt)
  show heading.where(level: 4): set text(size: 11pt)

  show heading.where(level: 1): set block(above: 2em, below: 2em)
  show heading.where(level: 2): set block(above: 2em, below: 2em)
  show heading.where(level: 3): set block(above: 2em, below: 2em)
  show heading.where(level: 4): set block(above: 2em, below: 2em)

  align(center)[
    #text(size: 17pt, weight: "bold")[#title]
  ]

  body
}
