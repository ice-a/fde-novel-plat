# 首次发布到 ice-a/fde-novel-plat。仅创建公开仓库，不更改已有仓库的可见性。
$ErrorActionPreference = 'Stop'
$repo = 'ice-a/fde-novel-plat'
$site = 'https://ice-a.github.io/fde-novel-plat/'
$url = "https://github.com/$repo.git"

function Invoke-Checked([string]$program, [string[]]$arguments) {
    & $program @arguments
    if ($LASTEXITCODE -ne 0) { throw "$program $($arguments[0]) 失败，退出码 $LASTEXITCODE" }
}

function Get-GitHubResource([string]$path) {
    # 仅把 GitHub 的 404 当作资源不存在，断网、限流或权限错误均中止。
    $ErrorActionPreference = 'Continue'
    $response = & gh api $path 2>&1
    if ($LASTEXITCODE -eq 0) { return (($response -join "`n") | ConvertFrom-Json) }
    if ("$response" -match 'HTTP 404\b') { return $null }
    throw "$response"
}

Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $account = Get-GitHubResource 'user'
    if ($account.login -ne 'ice-a') { throw '请先用 gh auth login 登录 GitHub 账号 ice-a。' }
    if (!(Test-Path -LiteralPath '.git')) { Invoke-Checked git @('init','-b','main') }
    $branch = Invoke-Checked git @('branch','--show-current')
    if ($branch -cnotin @('main','master')) { throw '请切换到 main 或 master 分支。' }
    $origin = (Invoke-Checked git @('remote')) -contains 'origin'
    if ($origin -and ((Invoke-Checked git @('remote','get-url','--push','--all','origin')) -join ',') -ne $url) {
        throw 'origin 推送地址与预期不符，请先核对。'
    }
    $remote = Get-GitHubResource "repos/$repo"
    if ($remote -and ($remote.full_name -ne $repo -or $remote.private -or ($remote.size -gt 0 -and $remote.default_branch -cne $branch))) {
        throw '同名仓库的名称、可见性或默认分支与预期不符，请核对。'
    }
    $pages = if ($remote) { Get-GitHubResource "repos/$repo/pages" }
    if ($pages -and ($pages.build_type -ne 'legacy' -or $pages.source.path -ne '/docs' -or $pages.source.branch -cne $branch)) {
        throw '仓库已有其他 Pages 发布来源，请先核对。'
    }
    if ($remote) {
        $heads = Invoke-Checked git @('ls-remote','--heads',$url)
        if ($heads) {
            $target = $heads | Where-Object { $_ -cmatch "\srefs/heads/$branch$" }
            if (!$target) { throw '远端已有其他分支，请核对仓库。' }
            & git merge-base --is-ancestor ($target -split '\s+')[0] HEAD
            if ($LASTEXITCODE -ne 0) { throw '远端已有未合并提交，已停止推送。' }
        }
    }
    if (!(Invoke-Checked git @('branch','--list',$branch))) {
        # 仅收录工作台源码、示例和文档。旧库、历史需求和本机插件配置不在清单中。
        $paths = @(
            '.gitignore','README.md','package.json','pnpm-lock.yaml','pnpm-workspace.yaml','tsconfig.base.json',
            'publish.cmd','scripts/publish.ps1','scripts/migrate.py','scripts/local-model.ps1',
            'apps/desktop/index.html','apps/desktop/package.json','apps/desktop/public/ink.svg',
            'apps/desktop/tsconfig.json','apps/desktop/vite.config.ts',
            'apps/desktop/src-tauri/Cargo.toml','apps/desktop/src-tauri/build.rs',
            'apps/desktop/src-tauri/src/main.rs','apps/desktop/src-tauri/tauri.conf.json',
            'apps/desktop/src/icons.tsx','apps/desktop/src/main.tsx','apps/desktop/src/markdown.ts',
            'apps/desktop/src/mountains.webp','apps/desktop/src/store.ts','apps/desktop/src/styles.css',
            'apps/desktop/src/workbench.tsx','apps/desktop/src/writer.tsx','apps/desktop/src/writing.ts',
            'apps/desktop/test/local.test.mjs','apps/desktop/test/writing.test.mjs',
            'design/workbench.html','docs/index.html','docs/design.md','docs/.nojekyll',
            'docs/assets/ink.svg','docs/assets/landscape.webp','docs/assets/site.css','docs/assets/site.js',
            'docs/skills/dialogue/SKILL.md'
        )
        $unexpected = Invoke-Checked git @('diff','--cached','--name-only') | Where-Object { $_ -cnotin $paths }
        if ($unexpected) { throw "暂存区中有清单之外的文件，请先核对：$unexpected" }
        Invoke-Checked git (@('add','--') + $paths)
        Invoke-Checked git @('diff','--cached','--stat')
        $email = "$($account.id)+ice-a@users.noreply.github.com"
        Invoke-Checked git @('-c','user.name=ice-a','-c',"user.email=$email",'commit','-m','Publish InkCase workspace and Chinese project site')
    } elseif (Invoke-Checked git @('status','--porcelain','--untracked-files=no')) {
        throw '工作区存在未提交改动。请先检查并提交要发布的文件。'
    }
    if (!$remote) {
        Invoke-Checked gh @('repo','create',$repo,'--public','--description','墨案 InkCase · 本地 AI 小说写作工作台','--homepage',$site)
    }
    if (!$origin -and !((Invoke-Checked git @('remote')) -contains 'origin')) { Invoke-Checked git @('remote','add','origin',$url) }
    Invoke-Checked git @('-c','credential.helper=','-c','credential.helper=!gh auth git-credential','push','-u','origin',$branch)
    $sha = Invoke-Checked git @('rev-parse','HEAD')
    if ((Get-GitHubResource "repos/$repo/commits/$branch").sha -ne $sha) { throw 'GitHub 上的提交与本地不一致。' }
    Write-Host "已推送 https://github.com/$repo ($sha)"
    if (!$pages) {
        Invoke-Checked gh @('api',"repos/$repo/pages",'-X','POST','-f','build_type=legacy','-f',"source[branch]=$branch",'-f','source[path]=/docs','--silent')
    }
    if ($remote -and $remote.homepage -ne $site) { Invoke-Checked gh @('repo','edit',$repo,'--homepage',$site) }
    Write-Host "正在等待 GitHub Pages 构建 $site"
    for ($i = 0; $i -lt 24; $i++) {
        Start-Sleep -Seconds 5
        $build = Get-GitHubResource "repos/$repo/pages/builds/latest"
        if ($build.commit -ne $sha) { continue }
        if ($build.status -eq 'errored') { throw $build.error.message }
        if ($build.status -eq 'built') {
            try { $page = Invoke-WebRequest -UseBasicParsing -Uri $site -TimeoutSec 10 } catch { continue }
            if ($page.StatusCode -eq 200 -and $page.Content -match 'InkCase') {
                Write-Host "主页已可访问 $site"
                return
            }
        }
    }
    Write-Warning "已配置 Pages，尚未验证主页。请查看 https://github.com/$repo/settings/pages"
} finally { Pop-Location }

