<!-- source: 7a431c2285 -->
# AI 어시스턴트

FerroChart agent skill은 코딩 어시스턴트에 플랫폼별 설치 방법, API 안내, 실용적인 예제를 제공하여 실제 FerroChart API에 맞게 차트를 만들도록 돕습니다. 차트 추가, 실시간 데이터 연결, 대시보드 스타일 설정, 기존 차트 마이그레이션에 사용할 수 있습니다.

## skill 설치

Claude Code에서 마켓플레이스를 추가하고 플러그인 설치 패널을 엽니다.

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

패널에서 **Install**을 선택합니다. 플러그인에는 `ferrochart` skill이 포함되어 있습니다. 지침과 주제별 참고 문서는
[`skills/ferrochart/`](https://github.com/0x0077/ferrochart/tree/main/skills/ferrochart)에 있습니다.
설치에 관한 자세한 내용은 [skill README](https://github.com/0x0077/ferrochart/blob/main/skills/ferrochart/README.md)를 참고하세요.

수동으로 설치하려면 저장소를 복제하거나 다운로드한 후 저장소 루트에서 다음 명령을 실행합니다.

```bash
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

Agent Skills를 지원하는 다른 도구에서는 `skills/ferrochart` 디렉터리 전체를 해당 도구의 skill 디렉터리에 복사하면 됩니다. `SKILL.md`와 `references/`를 함께 유지하세요. skill 설치는 어시스턴트에 지침을 추가하는 작업입니다. 애플리케이션용 FerroChart 라이브러리는 [웹](web.md), [Python](python.md), [Rust 데스크톱](desktop.md), [C, C++, C#](native.md) 가이드에 따라 별도로 설치해야 합니다.

## 구체적인 작업 요청

플랫폼, 데이터 형식, 원하는 동작을 함께 알려 주세요. 예를 들면 다음과 같습니다.

> FerroChart skill을 사용해 거래량과 이동평균선이 있는 React 캔들스틱 차트를 추가해 주세요. 데이터 피드는 UTC 밀리초 타임스탬프와 완전한 OHLC 봉을 보냅니다. 봉이 도착하면 차트를 업데이트하고, 컴포넌트가 언마운트될 때 리소스를 해제해 주세요.

어시스턴트가 필요한 플랫폼과 주제의 참고 문서만 읽고, 설치된 패키지의 타입 정의와 버전을 확인하고, 작성한 예제를 실행하도록 하세요. FerroChart 네이티브 API와 lightweight-charts 호환 진입점은 서로 다른 인터페이스입니다. 기존 연동을 변경할 때는 [마이그레이션 가이드](migrate.md)를 참고하세요.

## 텍스트로 문서 읽기

- [llms.txt](https://ferrochart.com/llms.txt)는 간결한 색인입니다. 어시스턴트에 제공하면 관련 가이드 장과 API 레퍼런스를 찾을 수 있습니다.
- [llms-full.txt](https://ferrochart.com/llms-full.txt)는 영어 가이드와 예제 목록을 하나의 텍스트 문서로 제공합니다. 더 폭넓은 배경 정보가 필요하고 큰 입력을 처리할 수 있을 때 사용하세요.
- [JavaScript API 개요](js-api.md)와 [자동 생성된 API 레퍼런스](https://ferrochart.com/docs/api)에서 메서드 이름과 옵션을 확인할 수 있습니다. [쿡북](cookbook.md)은 작업별 예제를 제공합니다.

이 텍스트 파일은 웹사이트와 같은 소스에서 생성됩니다. 범위가 명확한 작업에는 색인과 관련 장을 우선 사용하고, 현재 문서의 옵션을 적용하기 전에 설치된 라이브러리 버전을 확인하세요.
