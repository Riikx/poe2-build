@echo off
rem Baixa os icones das builds (uma vez) e converte para WebP.
rem Exemplos:  baixar-imagens.bat            (para compilar o app)
rem            baixar-imagens.bat --instalado (para o app ja instalado)
cd /d "%~dp0.."
python -m pip show pillow >nul 2>&1 || python -m pip install --user pillow
python "%~dp0baixar-imagens.py" %*
pause
