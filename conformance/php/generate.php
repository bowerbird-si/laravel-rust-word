<?php

// Runs every case in ../cases through phpoffice/phpword and writes ../fixtures/<group>.json with a
// provenance header.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

require __DIR__.'/observe.php';
require __DIR__.'/scenarios.php';
date_default_timezone_set('UTC');
error_reporting(E_ERROR | E_PARSE);
libxml_use_internal_errors(true);
$flags = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR;
$files = isset($argv[1]) ? [$argv[1]] : glob("$casesDir/*.json");
foreach ($files as $file) {
    $in = json_decode(file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $lines = [];
    foreach ($in['cases'] ?? [$in] as $case) {
        $dir = sys_get_temp_dir().'/word-'.bin2hex(random_bytes(8));
        mkdir($dir, 0700);
        ob_start();
        try {
            $result = scenario($case, $dir);
        } catch (Throwable $e) {
            if (getenv('WORD_DEBUG')) {
                fwrite(STDERR, $case['id'].' '.get_class($e).' '.$e->getMessage()."\n");
            }
            $result = ['error'=>(new ReflectionClass($e))->getShortName()];
        } finally {
            ob_end_clean();
            foreach (glob("$dir/*") as $tmp) unlink($tmp);
            rmdir($dir);
            libxml_clear_errors();
        }
        if (isset($argv[1]) && !isset($in['cases'])) {
            echo json_encode($result, $flags)."\n";
            continue;
        }
        $lines[] = json_encode(['id'=>$case['id'],'out'=>$result], $flags);
    }
    if (isset($argv[1])) {
        if (isset($in['cases'])) echo '{"cases":['.implode(",\n",$lines)."]}\n";
    } else {
        $meta = ['generator'=>'conformance/php/generate.php','php'=>PHP_VERSION,'packages'=>$versions];
        file_put_contents("$outDir/".basename($file), '{"generated_by":'.json_encode($meta,$flags).',"cases":['."\n".implode(",\n",$lines)."\n]}\n");
    }
}
