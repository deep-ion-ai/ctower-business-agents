//! O registro dos grupos do `cba admin` e a leitura dos argumentos (#493).
//!
//! Cada grupo é um dado: o nome, a descrição e as ações, e cada ação diz os
//! argumentos e as opções que aceita. A mesma descrição serve para ler os
//! argumentos, para a ajuda e para o esquema (`cba admin esquema --json`), então
//! as três não divergem. As sub-issues do épico #492 acrescentam um arquivo
//! `admin/<grupo>.rs` com o `GRUPO` e uma linha em [`super::GRUPOS`].
//!
//! As opções comuns entram sozinhas conforme a ação: `--confirmar` nas
//! destrutivas, `--simular` nas que têm prévia, `--credencial-stdin` e
//! `--credencial-env NOME` nas que recebem segredo. `--json` e `--help` valem em
//! qualquer posição.

use std::collections::BTreeMap;

use cba_core::dados::DiretorioDados;
use cba_repos::Secret;

use super::credencial::{self, Fonte};
use super::saida::{Codigo, ErroAdmin, Resultado};

/// Um grupo de comandos (`conexoes`, `projetos`, `app`...).
#[derive(Debug)]
pub struct Grupo {
    pub nome: &'static str,
    pub descricao: &'static str,
    pub acoes: &'static [Acao],
}

/// Uma ação de um grupo.
#[derive(Debug)]
pub struct Acao {
    pub nome: &'static str,
    pub descricao: &'static str,
    /// O que vai em `dados` no JSON de sucesso (para o esquema e a ajuda).
    pub retorno: &'static str,
    /// Argumentos posicionais, na ordem.
    pub argumentos: &'static [Argumento],
    pub opcoes: &'static [Opcao],
    /// Apaga ou troca algo que não volta: sem `--confirmar`, sai com código 1 e
    /// explica o que faria ([`Entrada::exigir_confirmacao`]).
    pub destrutiva: bool,
    /// Tem prévia na UI: com `--simular`, mostra a prévia sem gravar.
    pub simulavel: bool,
    pub credencial: Credencial,
    pub executar: fn(&Contexto, &Entrada) -> Resultado,
}

/// Se a ação recebe um segredo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credencial {
    Nenhuma,
    Opcional,
    Obrigatoria,
}

/// Um argumento posicional.
#[derive(Debug)]
pub struct Argumento {
    pub nome: &'static str,
    pub descricao: &'static str,
    pub obrigatorio: bool,
}

/// Uma opção `--nome` (sinalizador) ou `--nome VALOR`.
#[derive(Debug)]
pub struct Opcao {
    /// Sem os traços.
    pub nome: &'static str,
    /// Nome do valor na ajuda (`URL`); `None` num sinalizador.
    pub valor: Option<&'static str>,
    pub obrigatoria: bool,
    /// Pode aparecer mais de uma vez (lista).
    pub repetivel: bool,
    pub descricao: &'static str,
}

impl Opcao {
    /// Um sinalizador opcional.
    pub const fn sinal(nome: &'static str, descricao: &'static str) -> Self {
        Self {
            nome,
            valor: None,
            obrigatoria: false,
            repetivel: false,
            descricao,
        }
    }

    /// Uma opção com valor.
    pub const fn valor(
        nome: &'static str,
        valor: &'static str,
        obrigatoria: bool,
        descricao: &'static str,
    ) -> Self {
        Self {
            nome,
            valor: Some(valor),
            obrigatoria,
            repetivel: false,
            descricao,
        }
    }
}

/// Opções que só existem conforme a ação.
pub const CONFIRMAR: Opcao = Opcao::sinal(
    "confirmar",
    "faz a ação destrutiva; sem ela, o comando só explica o que faria",
);
pub const SIMULAR: Opcao = Opcao::sinal("simular", "mostra a prévia sem gravar nada");
pub const CREDENCIAL_STDIN: Opcao = Opcao::sinal(
    "credencial-stdin",
    "lê a credencial de uma linha da entrada padrão (sem eco no terminal)",
);
pub const CREDENCIAL_ENV: Opcao = Opcao::valor(
    "credencial-env",
    "NOME",
    false,
    "lê a credencial da variável de ambiente NOME",
);

/// Opções que valem em todo comando.
pub const GLOBAIS: &[(&str, &str)] = &[
    (
        "--json",
        "saída em JSON: {\"ok\": true, \"dados\": …} ou {\"ok\": false, \"erro\": {\"codigo\", \"mensagem\"}}",
    ),
    ("--help", "ajuda do comando (também -h)"),
];

/// Nomes que parecem levar o segredo como argumento: recusados com a
/// orientação certa.
const SEGREDO_COMO_ARGUMENTO: &[&str] = &[
    "credencial",
    "token",
    "senha",
    "password",
    "secret",
    "segredo",
];

impl Acao {
    /// As opções da ação mais as comuns que ela ganha.
    pub fn todas_as_opcoes(&self) -> Vec<&Opcao> {
        let mut v: Vec<&Opcao> = self.opcoes.iter().collect();
        if self.destrutiva {
            v.push(&CONFIRMAR);
        }
        if self.simulavel {
            v.push(&SIMULAR);
        }
        if self.credencial != Credencial::Nenhuma {
            v.push(&CREDENCIAL_STDIN);
            v.push(&CREDENCIAL_ENV);
        }
        v
    }
}

/// O que a ação recebe do processo.
#[derive(Debug, Clone)]
pub struct Contexto {
    pub dados: DiretorioDados,
}

/// Os argumentos lidos de uma ação.
#[derive(Debug, Default)]
pub struct Entrada {
    valores: BTreeMap<&'static str, Vec<String>>,
    argumentos: BTreeMap<&'static str, String>,
    pub json: bool,
    credencial: Option<Fonte>,
}

impl Entrada {
    /// Valor de uma opção (o último, se repetida).
    pub fn valor(&self, nome: &str) -> Option<&str> {
        self.valores
            .get(nome)
            .and_then(|v| v.last())
            .map(String::as_str)
    }

    /// Todos os valores de uma opção repetível.
    pub fn valores(&self, nome: &str) -> &[String] {
        self.valores.get(nome).map_or(&[], Vec::as_slice)
    }

    /// Se o sinalizador foi passado.
    pub fn sinal(&self, nome: &str) -> bool {
        self.valores.contains_key(nome)
    }

    /// Valor de um argumento posicional.
    pub fn argumento(&self, nome: &str) -> Option<&str> {
        self.argumentos.get(nome).map(String::as_str)
    }

    pub fn confirmar(&self) -> bool {
        self.sinal(CONFIRMAR.nome)
    }

    pub fn simular(&self) -> bool {
        self.sinal(SIMULAR.nome)
    }

    /// Para a ação destrutiva sem `--confirmar`: o erro diz o que seria feito
    /// (código 1).
    pub fn exigir_confirmacao(&self, o_que_faria: &str) -> Result<(), ErroAdmin> {
        if self.confirmar() {
            return Ok(());
        }
        Err(ErroAdmin::novo(
            Codigo::ConfirmacaoNecessaria,
            format!(
                "{}. Nada foi feito: repita com --confirmar para fazer.",
                o_que_faria.trim_end_matches('.')
            ),
        ))
    }

    /// Se `--credencial-stdin` ou `--credencial-env` foi passada (sem ler nada).
    pub fn pediu_credencial(&self) -> bool {
        self.credencial.is_some()
    }

    /// A credencial pedida por `--credencial-stdin` ou `--credencial-env`, lida
    /// agora e já no mascaramento central. `None` se nenhuma foi pedida.
    pub fn credencial(&self) -> Result<Option<Secret>, ErroAdmin> {
        self.credencial.as_ref().map(credencial::ler).transpose()
    }
}

/// Lê os argumentos de uma ação (depois de `<grupo> <ação>`, sem `--json` e
/// `--help`). Erro de uso com a mensagem para o analista.
pub fn ler_entrada(acao: &Acao, args: &[String], prefixo: &str) -> Result<Entrada, ErroAdmin> {
    let opcoes = acao.todas_as_opcoes();
    let uso = |m: String| ErroAdmin::uso(format!("{m}. Veja: {prefixo} --help"));
    let mut entrada = Entrada::default();
    let mut posicionais = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        let Some(resto) = a.strip_prefix("--") else {
            if a.starts_with('-') && a.len() > 1 {
                return Err(uso(format!("opção desconhecida: {a}")));
            }
            posicionais.push(a.clone());
            continue;
        };
        let (nome, junto) = match resto.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (resto, None),
        };
        let Some(opcao) = opcoes.iter().find(|o| o.nome == nome) else {
            if SEGREDO_COMO_ARGUMENTO.contains(&nome) {
                return Err(uso(format!(
                    "--{nome} não é aceita: o segredo nunca vai como argumento. Use \
                     --credencial-stdin (uma linha na entrada padrão) ou --credencial-env NOME"
                )));
            }
            return Err(uso(format!("opção desconhecida: --{nome}")));
        };
        let valor = match (opcao.valor, junto) {
            (None, Some(_)) => return Err(uso(format!("--{nome} não leva valor"))),
            (None, None) => None,
            (Some(_), Some(v)) => Some(v),
            (Some(rotulo), None) => match args.get(i) {
                Some(v) => {
                    i += 1;
                    Some(v.clone())
                }
                None => return Err(uso(format!("--{nome} precisa de um valor ({rotulo})"))),
            },
        };
        let lista = entrada.valores.entry(opcao.nome).or_default();
        if !lista.is_empty() && !opcao.repetivel {
            return Err(uso(format!("--{nome} foi passada mais de uma vez")));
        }
        lista.extend(valor);
    }
    if posicionais.len() > acao.argumentos.len() {
        return Err(uso(format!(
            "argumento a mais: {}",
            posicionais[acao.argumentos.len()]
        )));
    }
    for (arg, valor) in acao.argumentos.iter().zip(posicionais) {
        entrada.argumentos.insert(arg.nome, valor);
    }
    if let Some(a) = acao
        .argumentos
        .iter()
        .find(|a| a.obrigatorio && !entrada.argumentos.contains_key(a.nome))
    {
        return Err(uso(format!("falta o argumento <{}>", a.nome)));
    }
    if let Some(o) = opcoes
        .iter()
        .find(|o| o.obrigatoria && !entrada.valores.contains_key(o.nome))
    {
        return Err(uso(format!(
            "falta a opção --{}{}",
            o.nome,
            o.valor.map(|v| format!(" {v}")).unwrap_or_default()
        )));
    }
    let stdin = entrada.sinal(CREDENCIAL_STDIN.nome);
    let env = entrada.valor(CREDENCIAL_ENV.nome).map(str::to_string);
    entrada.credencial = match (stdin, env) {
        (true, Some(_)) => {
            return Err(uso(
                "use --credencial-stdin ou --credencial-env, não as duas".into(),
            ));
        }
        (true, None) => Some(Fonte::Stdin),
        (false, Some(nome)) => Some(Fonte::Ambiente(nome)),
        (false, None) => None,
    };
    if acao.credencial == Credencial::Obrigatoria && entrada.credencial.is_none() {
        return Err(uso(
            "falta a credencial: use --credencial-stdin ou --credencial-env NOME".into(),
        ));
    }
    Ok(entrada)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::admin::saida::Saida;

    fn nada(_: &Contexto, _: &Entrada) -> Resultado {
        Ok(Saida::nova((), ""))
    }

    const ACAO: Acao = Acao {
        nome: "salvar",
        descricao: "salva",
        retorno: "a coisa salva",
        argumentos: &[Argumento {
            nome: "id",
            descricao: "identificador",
            obrigatorio: true,
        }],
        opcoes: &[
            Opcao::valor("endereco", "URL", true, "endereço"),
            Opcao::sinal("forcar", "força"),
            Opcao {
                nome: "pasta",
                valor: Some("CAMINHO"),
                obrigatoria: false,
                repetivel: true,
                descricao: "pastas",
            },
        ],
        destrutiva: true,
        simulavel: true,
        credencial: Credencial::Opcional,
        executar: nada,
    };

    fn ler(args: &[&str]) -> Result<Entrada, ErroAdmin> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        ler_entrada(&ACAO, &args, "cba admin x salvar")
    }

    #[test]
    fn le_argumentos_opcoes_e_listas() {
        let e = ler(&[
            "abc",
            "--endereco",
            "https://exemplo.test",
            "--pasta=a",
            "--pasta",
            "b",
            "--forcar",
            "--confirmar",
            "--simular",
        ])
        .unwrap();
        assert_eq!(e.argumento("id"), Some("abc"));
        assert_eq!(e.valor("endereco"), Some("https://exemplo.test"));
        assert_eq!(e.valores("pasta"), ["a", "b"]);
        assert!(e.sinal("forcar") && e.confirmar() && e.simular());
        assert!(e.credencial().unwrap().is_none());
    }

    #[test]
    fn erros_de_uso() {
        let casos: &[(&[&str], &str)] = &[
            (&["--endereco", "u"], "falta o argumento <id>"),
            (&["abc"], "falta a opção --endereco URL"),
            (&["abc", "--endereco"], "--endereco precisa de um valor"),
            (
                &["abc", "--endereco", "u", "--outra"],
                "opção desconhecida: --outra",
            ),
            (&["abc", "--endereco", "u", "-x"], "opção desconhecida: -x"),
            (&["abc", "def", "--endereco", "u"], "argumento a mais: def"),
            (
                &["abc", "--endereco", "u", "--endereco", "v"],
                "mais de uma vez",
            ),
            (
                &["abc", "--endereco", "u", "--forcar=sim"],
                "não leva valor",
            ),
            (
                &["abc", "--endereco", "u", "--token", "x"],
                "--credencial-stdin",
            ),
            (
                &["abc", "--endereco", "u", "--credencial=x"],
                "nunca vai como argumento",
            ),
            (
                &[
                    "abc",
                    "--endereco",
                    "u",
                    "--credencial-stdin",
                    "--credencial-env",
                    "X",
                ],
                "não as duas",
            ),
        ];
        for (args, trecho) in casos {
            let e = ler(args).unwrap_err();
            assert_eq!(e.codigo, Codigo::Uso, "{args:?}");
            assert!(e.mensagem.contains(trecho), "{args:?}: {}", e.mensagem);
            assert!(
                e.mensagem.contains("cba admin x salvar --help"),
                "{}",
                e.mensagem
            );
        }
    }

    #[test]
    fn opcoes_comuns_so_nas_acoes_que_as_tem() {
        const SIMPLES: Acao = Acao {
            nome: "ver",
            descricao: "vê",
            retorno: "",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: nada,
        };
        for opcao in ["--confirmar", "--simular", "--credencial-stdin"] {
            let e = ler_entrada(&SIMPLES, &[opcao.to_string()], "p").unwrap_err();
            assert_eq!(e.codigo, Codigo::Uso, "{opcao}");
        }
        assert_eq!(ACAO.todas_as_opcoes().len(), 3 + 4);
    }

    #[test]
    fn destrutiva_sem_confirmar_explica_o_que_faria() {
        let e = ler(&["abc", "--endereco", "u"]).unwrap();
        let erro = e
            .exigir_confirmacao("Removeria a conexão \"abc\" e a credencial dela.")
            .unwrap_err();
        assert_eq!(erro.codigo, Codigo::ConfirmacaoNecessaria);
        assert_eq!(erro.codigo.saida(), 1);
        assert_eq!(
            erro.mensagem,
            "Removeria a conexão \"abc\" e a credencial dela. Nada foi feito: repita com \
             --confirmar para fazer."
        );
        let e = ler(&["abc", "--endereco", "u", "--confirmar"]).unwrap();
        assert!(e.exigir_confirmacao("x").is_ok());
    }

    #[test]
    fn credencial_obrigatoria_exige_uma_fonte() {
        const COM: Acao = Acao {
            nome: "guardar",
            descricao: "",
            retorno: "",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Obrigatoria,
            executar: nada,
        };
        let e = ler_entrada(&COM, &[], "p").unwrap_err();
        assert!(e.mensagem.contains("falta a credencial"), "{}", e.mensagem);
        let e = ler_entrada(&COM, &["--credencial-env".into(), "CBA_X".into()], "p").unwrap();
        assert_eq!(e.credencial, Some(Fonte::Ambiente("CBA_X".into())));
    }
}
