@echo off
setlocal
cd /d "%~dp0"
set "DATA=%LOCALAPPDATA%\Voxarium"
set "MODEL=%DATA%\modelli\voxcpm2"
set "OUT=%DATA%\speed-test"
if not exist "%MODEL%\model.safetensors" (
  echo VoxCPM2 completo non trovato in "%MODEL%".
  pause
  exit /b 1
)
echo Chiudi Voxarium prima di continuare: la scheda grafica deve essere libera.
echo La prova dura circa 15-30 minuti. Tieni il portatile collegato alla corrente.
pause
if exist "%OUT%" rmdir /s /q "%OUT%"
mkdir "%OUT%"
speed-vulkan.exe "%MODEL%" "%OUT%"
speed-tuned.exe "%MODEL%" "%OUT%"
speed-today.exe "%MODEL%" "%OUT%"
echo.
echo Fatto. I risultati sono in "%OUT%\results.txt"
pause
