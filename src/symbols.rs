#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolCategory {
    Greek,
    Operators,
    Relations,
    Arrows,
    LogicSets,
    Delimiters,
}

impl SymbolCategory {
    pub const ALL: &'static [SymbolCategory] = &[
        SymbolCategory::Greek,
        SymbolCategory::Operators,
        SymbolCategory::Relations,
        SymbolCategory::Arrows,
        SymbolCategory::LogicSets,
        SymbolCategory::Delimiters,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SymbolCategory::Greek => "Greek",
            SymbolCategory::Operators => "Operators",
            SymbolCategory::Relations => "Relations",
            SymbolCategory::Arrows => "Arrows",
            SymbolCategory::LogicSets => "Logic & Sets",
            SymbolCategory::Delimiters => "Delimiters & Accents",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LatexSymbol {
    pub glyph: &'static str,
    pub command: &'static str,
    pub name: &'static str,
    pub category: SymbolCategory,
}

pub const SYMBOLS: &[LatexSymbol] = &[
    // Greek lowercase
    LatexSymbol { glyph: "α", command: r"\alpha", name: "alpha", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "β", command: r"\beta", name: "beta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "γ", command: r"\gamma", name: "gamma", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "δ", command: r"\delta", name: "delta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ϵ", command: r"\epsilon", name: "epsilon", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ε", command: r"\varepsilon", name: "varepsilon", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ζ", command: r"\zeta", name: "zeta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "η", command: r"\eta", name: "eta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "θ", command: r"\theta", name: "theta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ϑ", command: r"\vartheta", name: "vartheta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ι", command: r"\iota", name: "iota", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "κ", command: r"\kappa", name: "kappa", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "λ", command: r"\lambda", name: "lambda", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "μ", command: r"\mu", name: "mu", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ν", command: r"\nu", name: "nu", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ξ", command: r"\xi", name: "xi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "π", command: r"\pi", name: "pi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ρ", command: r"\rho", name: "rho", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "σ", command: r"\sigma", name: "sigma", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "τ", command: r"\tau", name: "tau", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "υ", command: r"\upsilon", name: "upsilon", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ϕ", command: r"\phi", name: "phi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "φ", command: r"\varphi", name: "varphi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "χ", command: r"\chi", name: "chi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ψ", command: r"\psi", name: "psi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "ω", command: r"\omega", name: "omega", category: SymbolCategory::Greek },
    // Greek uppercase
    LatexSymbol { glyph: "Γ", command: r"\Gamma", name: "Gamma", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Δ", command: r"\Delta", name: "Delta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Θ", command: r"\Theta", name: "Theta", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Λ", command: r"\Lambda", name: "Lambda", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Ξ", command: r"\Xi", name: "Xi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Π", command: r"\Pi", name: "Pi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Σ", command: r"\Sigma", name: "Sigma", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Φ", command: r"\Phi", name: "Phi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Ψ", command: r"\Psi", name: "Psi", category: SymbolCategory::Greek },
    LatexSymbol { glyph: "Ω", command: r"\Omega", name: "Omega", category: SymbolCategory::Greek },

    // Operators
    LatexSymbol { glyph: "±", command: r"\pm", name: "plus minus", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∓", command: r"\mp", name: "minus plus", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "×", command: r"\times", name: "times multiply", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "÷", command: r"\div", name: "divide", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "·", command: r"\cdot", name: "center dot", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∘", command: r"\circ", name: "circle compose", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "⊕", command: r"\oplus", name: "direct sum oplus", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "⊗", command: r"\otimes", name: "tensor product otimes", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∑", command: r"\sum", name: "sum summation", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∏", command: r"\prod", name: "product", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∫", command: r"\int", name: "integral", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∮", command: r"\oint", name: "contour integral", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∂", command: r"\partial", name: "partial derivative", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∇", command: r"\nabla", name: "nabla gradient", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "√", command: r"\sqrt{}", name: "square root", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "∞", command: r"\infty", name: "infinity", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "…", command: r"\dots", name: "ellipsis dots", category: SymbolCategory::Operators },
    LatexSymbol { glyph: "⋯", command: r"\cdots", name: "center dots", category: SymbolCategory::Operators },

    // Relations
    LatexSymbol { glyph: "≤", command: r"\le", name: "less than or equal", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≥", command: r"\ge", name: "greater than or equal", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≠", command: r"\neq", name: "not equal", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≈", command: r"\approx", name: "approximately", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≡", command: r"\equiv", name: "equivalent congruent", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "∼", command: r"\sim", name: "similar tilde", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≃", command: r"\simeq", name: "similar equal", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≅", command: r"\cong", name: "congruent", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "∝", command: r"\propto", name: "proportional", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≪", command: r"\ll", name: "much less", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "≫", command: r"\gg", name: "much greater", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "⊥", command: r"\perp", name: "perpendicular orthogonal", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "∥", command: r"\parallel", name: "parallel", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "⊢", command: r"\vdash", name: "proves turnstile", category: SymbolCategory::Relations },
    LatexSymbol { glyph: "⊨", command: r"\models", name: "models", category: SymbolCategory::Relations },

    // Arrows
    LatexSymbol { glyph: "→", command: r"\to", name: "right arrow to", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "←", command: r"\leftarrow", name: "left arrow", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "↔", command: r"\leftrightarrow", name: "left right arrow", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "⇒", command: r"\Rightarrow", name: "implies double right", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "⇐", command: r"\Leftarrow", name: "implied by double left", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "⇔", command: r"\Leftrightarrow", name: "iff equivalent", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "↦", command: r"\mapsto", name: "maps to", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "↑", command: r"\uparrow", name: "up arrow", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "↓", command: r"\downarrow", name: "down arrow", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "⟶", command: r"\longrightarrow", name: "long right arrow", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "⟹", command: r"\Longrightarrow", name: "long implies", category: SymbolCategory::Arrows },
    LatexSymbol { glyph: "↪", command: r"\hookrightarrow", name: "hook right arrow", category: SymbolCategory::Arrows },

    // Logic & Sets
    LatexSymbol { glyph: "∀", command: r"\forall", name: "for all universal", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∃", command: r"\exists", name: "exists existential", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "¬", command: r"\neg", name: "not negation", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∧", command: r"\land", name: "logical and", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∨", command: r"\lor", name: "logical or", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∈", command: r"\in", name: "element in", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∉", command: r"\notin", name: "not in", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "⊂", command: r"\subset", name: "subset", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "⊆", command: r"\subseteq", name: "subset equal", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∪", command: r"\cup", name: "union", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∩", command: r"\cap", name: "intersection", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "∅", command: r"\emptyset", name: "empty set", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "ℝ", command: r"\mathbb{R}", name: "real numbers", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "ℕ", command: r"\mathbb{N}", name: "natural numbers", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "ℤ", command: r"\mathbb{Z}", name: "integers", category: SymbolCategory::LogicSets },
    LatexSymbol { glyph: "ℂ", command: r"\mathbb{C}", name: "complex numbers", category: SymbolCategory::LogicSets },

    // Delimiters & Accents
    LatexSymbol { glyph: "⟨", command: r"\langle", name: "left angle bracket", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "⟩", command: r"\rangle", name: "right angle bracket", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "⌈", command: r"\lceil", name: "left ceiling", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "⌉", command: r"\rceil", name: "right ceiling", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "⌊", command: r"\lfloor", name: "left floor", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "⌋", command: r"\rfloor", name: "right floor", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "‖", command: r"\|", name: "norm double bar", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "x̂", command: r"\hat{x}", name: "hat accent", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "x̄", command: r"\bar{x}", name: "bar overline", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "x⃗", command: r"\vec{x}", name: "vector arrow", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "x̃", command: r"\tilde{x}", name: "tilde accent", category: SymbolCategory::Delimiters },
    LatexSymbol { glyph: "ẋ", command: r"\dot{x}", name: "dot derivative", category: SymbolCategory::Delimiters },
];
