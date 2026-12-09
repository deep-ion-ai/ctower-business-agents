#!/usr/bin/env python3
"""Testes do packaging/install/install.sh sem release real.

Monta uma release falsa em disco, aponta o script para ela com CBA_BASE_URL=file://...
e roda em --dry-run, que baixa e confere o SHA-256 mas não instala nada. Os testes do
comando cba no PATH instalam de verdade, mas num HOME temporário e com hdiutil, ditto,
open e xcode-select falsos (só o que o script usa deles).

Uso: python3 -m unittest discover -s packaging/tests -p 'test_*.py'
Shell: CBA_TEST_SH (padrão: sh).
"""
import hashlib
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "install" / "install.sh"
SHELL = os.environ.get("CBA_TEST_SH", "sh")
DMG = "cba-macos-universal.dmg"

PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Ctower Business Agents</string>
  <key>CFBundleShortVersionString</key>
  <string>{versao}</string>
</dict>
</plist>
"""

MARCADOR = "# cba: comando do Ctower Business Agents"

# Imitam o necessário das ferramentas do macOS. O hdiutil "monta" um DMG com o app.
FALSOS = {
    "hdiutil": """#!/bin/sh
[ "$1" = attach ] || exit 0
while [ $# -gt 0 ]; do [ "$1" = -mountpoint ] && mp=$2; shift; done
app="$mp/Ctower Business Agents.app/Contents"
mkdir -p "$app/MacOS"
printf '#!/bin/sh\necho cba 0.1.0\n' >"$app/MacOS/cba"
chmod +x "$app/MacOS/cba"
cat >"$app/Info.plist" <<'FIM'
""" + PLIST.format(versao="0.1.0") + """FIM
""",
    "ditto": '#!/bin/sh\ncp -R "$1" "$2"\n',
    "open": "#!/bin/sh\nexit 0\n",
    "xcode-select": "#!/bin/sh\nexit 0\n",
}


class InstallShTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.raiz = Path(self._tmp.name)
        self.home = self.raiz / "home"
        self.home.mkdir()
        self.release = self.raiz / "releases"

    def tearDown(self):
        self._tmp.cleanup()

    def publicar(self, versao="0.1.0", conteudo=b"dmg falso", hash_publicado=None, listar=True):
        pasta = self.release / "download" / f"v{versao}"
        pasta.mkdir(parents=True)
        (pasta / DMG).write_bytes(conteudo)
        h = hash_publicado or hashlib.sha256(conteudo).hexdigest()
        linhas = [f"{'0' * 64}  cba-windows-x64-setup.exe"]
        if listar:
            linhas.append(f"{h}  {DMG}")
        (pasta / "SHA256SUMS").write_text("\n".join(linhas) + "\n")

    def instalar_app(self, versao):
        contents = self.home / "Applications" / "Ctower Business Agents.app" / "Contents"
        contents.mkdir(parents=True)
        (contents / "Info.plist").write_text(PLIST.format(versao=versao))

    def ferramentas_falsas(self):
        pasta = self.raiz / "falsos"
        pasta.mkdir()
        for nome, conteudo in FALSOS.items():
            (pasta / nome).write_text(conteudo)
            (pasta / nome).chmod(0o755)
        return pasta

    def rodar(self, *args, plataforma="macos", path_extra=()):
        env = {
            "PATH": os.pathsep.join([*map(str, path_extra), os.environ["PATH"]]),
            "HOME": str(self.home),
            "CBA_PLATFORM": plataforma,
            "CBA_BASE_URL": f"file://{self.release}",
        }
        # Sessão nova: sem /dev/tty, como num CI ou num `curl | sh` sem terminal.
        return subprocess.run(
            [SHELL, str(SCRIPT), *args],
            env=env,
            capture_output=True,
            text=True,
            stdin=subprocess.DEVNULL,
            start_new_session=True,
            timeout=60,
        )

    def test_hash_certo_passa(self):
        self.publicar()
        r = self.rodar("--dry-run", "--version", "0.1.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("SHA-256 conferido: " + DMG, r.stdout)
        self.assertIn("nada foi instalado", r.stdout)
        self.assertFalse((self.home / "Applications").exists())

    def test_hash_divergente_aborta(self):
        self.publicar(hash_publicado="ab" * 32)
        r = self.rodar("--dry-run", "--version", "0.1.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("SHA-256 não confere", r.stderr)
        self.assertIn("Instalação abortada", r.stderr)

    def test_asset_fora_do_sha256sums_aborta(self):
        self.publicar(listar=False)
        r = self.rodar("--dry-run", "--version", "v0.1.0")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("não lista " + DMG, r.stderr)

    def test_mesma_versao_nao_reinstala(self):
        # Sem release publicada: se tentasse baixar, falharia.
        self.instalar_app("0.1.0")
        r = self.rodar("--dry-run", "--version", "0.1.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("versão 0.1.0 já instalada", r.stdout)
        self.assertNotIn("Baixando", r.stdout)

    def test_versao_diferente_atualiza(self):
        self.instalar_app("0.0.9")
        self.publicar()
        r = self.rodar("--dry-run", "--version", "0.1.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("(instalada: 0.0.9)", r.stdout)
        self.assertIn("SHA-256 conferido", r.stdout)

    def test_log_em_arquivo(self):
        self.publicar()
        self.rodar("--dry-run", "--version", "0.1.0")
        log = self.home / "Library" / "Logs" / "cba-install.log"
        self.assertIn("SHA-256 conferido", log.read_text())

    def test_linux_sem_binario_oferece_from_source(self):
        r = self.rodar("--dry-run", plataforma="linux")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("--from-source", r.stdout)
        self.assertTrue((self.home / ".local" / "state" / "cba" / "install.log").exists())

    def test_sem_terminal_e_sem_yes_nao_faz_nada(self):
        r = self.rodar(plataforma="linux")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("--yes", r.stderr)

    # --- Comando cba no PATH ------------------------------------------------

    def instalar_macos(self, *path_extra):
        return self.rodar("--yes", "--version", "0.1.0", path_extra=[self.falsos, *path_extra])

    def blocos(self, perfil):
        arquivo = self.home / perfil
        return arquivo.read_text().count(MARCADOR) if arquivo.exists() else 0

    def test_macos_cria_link_e_bloco_no_zprofile(self):
        self.publicar()
        self.falsos = self.ferramentas_falsas()
        r = self.instalar_macos()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("põe ~/.local/bin no PATH em ~/.zprofile", r.stdout)
        link = self.home / ".local" / "bin" / "cba"
        self.assertTrue(link.is_symlink())
        alvo = self.home / "Applications" / "Ctower Business Agents.app" / "Contents" / "MacOS" / "cba"
        self.assertEqual(Path(os.readlink(link)), alvo)
        self.assertEqual(subprocess.run([str(link)], capture_output=True, text=True).stdout.strip(), "cba 0.1.0")
        zprofile = (self.home / ".zprofile").read_text()
        self.assertIn(MARCADOR + " (install.sh)\n", zprofile)
        self.assertIn('export PATH="$HOME/.local/bin:$PATH"', zprofile)
        self.assertFalse((self.home / ".bash_profile").exists())
        self.assertIn("abra um terminal novo", r.stdout)

    def test_macos_segunda_vez_nao_duplica_o_bloco(self):
        self.publicar()
        self.falsos = self.ferramentas_falsas()
        self.assertEqual(self.instalar_macos().returncode, 0)
        r = self.instalar_macos()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("versão 0.1.0 já instalada", r.stdout)
        self.assertIn("já está no PATH ou no perfil do shell", r.stdout)
        self.assertEqual(self.blocos(".zprofile"), 1)
        self.assertTrue((self.home / ".local" / "bin" / "cba").is_symlink())

    def test_macos_bash_profile_existente_tambem_recebe(self):
        self.publicar()
        self.falsos = self.ferramentas_falsas()
        (self.home / ".bash_profile").write_text("# perfil de exemplo\n")
        r = self.instalar_macos()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.blocos(".zprofile"), 1)
        self.assertEqual(self.blocos(".bash_profile"), 1)
        self.assertTrue((self.home / ".bash_profile").read_text().startswith("# perfil de exemplo\n"))

    def test_macos_local_bin_ja_no_path_nao_mexe_no_perfil(self):
        self.publicar()
        self.falsos = self.ferramentas_falsas()
        r = self.instalar_macos(self.home / ".local" / "bin")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue((self.home / ".local" / "bin" / "cba").is_symlink())
        self.assertFalse((self.home / ".zprofile").exists())
        self.assertIn("rode 'cba --version'", r.stdout)
        self.assertNotIn("abra um terminal novo", r.stdout)

    def test_macos_nao_sobrescreve_cba_que_nao_e_link(self):
        self.publicar()
        self.falsos = self.ferramentas_falsas()
        existente = self.home / ".local" / "bin" / "cba"
        existente.parent.mkdir(parents=True)
        existente.write_text("outro programa\n")
        r = self.instalar_macos()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("não é um link", r.stdout)
        self.assertEqual(existente.read_text(), "outro programa\n")

    def test_dry_run_nao_cria_link_nem_perfil(self):
        self.publicar()
        r = self.rodar("--dry-run", "--version", "0.1.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("comando cba: link em ~/.local/bin/cba", r.stdout)
        self.assertFalse((self.home / ".local" / "bin").exists())
        self.assertFalse((self.home / ".zprofile").exists())

    def test_linux_ja_instalado_bloco_no_profile(self):
        bin_ = self.home / ".local" / "bin"
        bin_.mkdir(parents=True)
        (bin_ / "cba").write_text("#!/bin/sh\n")
        (bin_ / "cba").chmod(0o755)
        estado = self.home / ".local" / "state" / "cba"
        estado.mkdir(parents=True)
        (estado / "installed-version").write_text("0.1.0\n")
        (self.home / ".profile").write_text("# perfil de exemplo\n")
        for _ in range(2):
            r = self.rodar("--yes", "--version", "0.1.0", plataforma="linux")
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.blocos(".profile"), 1)
        self.assertFalse((self.home / ".zprofile").exists())

    def test_opcao_desconhecida(self):
        r = self.rodar("--nao-existe")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("opção desconhecida", r.stderr)


if __name__ == "__main__":
    unittest.main()
