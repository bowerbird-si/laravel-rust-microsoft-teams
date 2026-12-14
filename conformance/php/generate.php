<?php

declare(strict_types=1);

/**
 * Generates conformance/fixtures/*.json from laravel-notification-channels/microsoft-teams v2.2.2.
 *
 * Uses a Guzzle MockHandler with Illuminate\Http\Client\Factory; never touches the network.
 * Uses synthetic RFC 2606 example.test webhook URLs only.
 */

use GuzzleHttp\Exception\ConnectException;
use GuzzleHttp\Handler\MockHandler;
use GuzzleHttp\HandlerStack;
use GuzzleHttp\Middleware;
use GuzzleHttp\Psr7\Request;
use GuzzleHttp\Psr7\Response;
use Illuminate\Http\Client\Factory as HttpFactory;
use Illuminate\Notifications\Notifiable;
use Illuminate\Notifications\Notification;
use NotificationChannels\MicrosoftTeams\Actions\ActionOpenUrl;
use NotificationChannels\MicrosoftTeams\ContentBlocks\Fact;
use NotificationChannels\MicrosoftTeams\ContentBlocks\FactSet;
use NotificationChannels\MicrosoftTeams\ContentBlocks\Icon;
use NotificationChannels\MicrosoftTeams\ContentBlocks\TextBlock;
use NotificationChannels\MicrosoftTeams\Exceptions\CouldNotSendNotification;
use NotificationChannels\MicrosoftTeams\MicrosoftTeams;
use NotificationChannels\MicrosoftTeams\MicrosoftTeamsAdaptiveCard;
use NotificationChannels\MicrosoftTeams\MicrosoftTeamsChannel;

require __DIR__.'/vendor/autoload.php';

const SYNTHETIC_WEBHOOK_URL = 'https://webhook.example.test/workflows/synthetic-channel-001/triggers/manual/paths/invoke';
const SYNTHETIC_ALT_WEBHOOK_URL = 'https://webhook.example.test/workflows/synthetic-channel-002/triggers/manual/paths/invoke';

/**
 * @param  list<Response|\Throwable>  $responses
 * @return array{teams: MicrosoftTeams, history: array<int, array<string, mixed>>}
 */
function makeMockTeams(array $responses): array
{
    $history = [];
    $mock = new MockHandler($responses);
    $stack = HandlerStack::create($mock);
    $stack->push(Middleware::history($history));

    $factory = new class($stack) extends HttpFactory
    {
        public function __construct(private readonly HandlerStack $customStack)
        {
            parent::__construct();
        }

        public function newPendingRequest()
        {
            return parent::newPendingRequest()->withOptions(['handler' => $this->customStack]);
        }
    };

    $teams = new MicrosoftTeams($factory);

    return ['teams' => $teams, 'history' => &$history];
}

/**
 * @param  array<string, mixed>  $transaction
 * @return array<string, mixed>
 */
function normalizeTransaction(array $transaction): array
{
    /** @var Request $request */
    $request = $transaction['request'];
    $rawBody = (string) $request->getBody();
    $decoded = $rawBody === '' ? null : json_decode($rawBody, true);

    $headers = [];
    if ($request->hasHeader('Content-Type')) {
        $headers['content-type'] = $request->getHeaderLine('Content-Type');
    }
    ksort($headers);

    return [
        'method' => $request->getMethod(),
        'url' => (string) $request->getUri(),
        'headers' => $headers === [] ? new stdClass : $headers,
        'json' => $decoded,
    ];
}

/**
 * @param  callable(): mixed  $fn
 * @return array<string, mixed>
 */
function captureOutcome(callable $fn): array
{
    try {
        $value = $fn();
        if ($value instanceof \Psr\Http\Message\ResponseInterface) {
            return [
                'ok' => true,
                'status' => $value->getStatusCode(),
                'body' => (string) $value->getBody(),
            ];
        }

        return [
            'ok' => true,
            'result' => $value,
        ];
    } catch (CouldNotSendNotification $e) {
        return [
            'ok' => false,
            'exception' => CouldNotSendNotification::class,
            'message' => $e->getMessage(),
        ];
    }
}

// =============================================================================
// 1. Adaptive Card & ContentBlock / Action builder cases (card.json)
// =============================================================================

$cardCases = [];

$cardCases[] = [
    'id' => 'card:create:default',
    'ability' => 'card.create',
    'input' => ['op' => 'create'],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()->toArray(),
        'to_not_given' => MicrosoftTeamsAdaptiveCard::create()->toNotGiven(),
    ],
];

$cardCases[] = [
    'id' => 'card:title:basic',
    'ability' => 'card.title',
    'input' => ['title' => 'Subscription Created'],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()->title('Subscription Created')->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:title:overwrite',
    'ability' => 'card.title',
    'input' => ['titles' => ['First Title', 'Second Title']],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()->title('First Title')->title('Second Title')->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:title:after-content-overwrites-index-zero',
    'ability' => 'card.title',
    'input' => [
        'content_first' => ['First block', 'Second block'],
        'title_after' => 'Overwriting Heading',
    ],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->content([
                TextBlock::create()->setText('First block'),
                TextBlock::create()->setText('Second block'),
            ])
            ->title('Overwriting Heading')
            ->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:full-width',
    'ability' => 'card.full_width',
    'input' => ['full_width' => true],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()->fullWidth()->toArray(),
    ],
];

$cardWithTo = MicrosoftTeamsAdaptiveCard::create()->to(SYNTHETIC_WEBHOOK_URL);
$cardCases[] = [
    'id' => 'card:to:valid',
    'ability' => 'card.to',
    'input' => ['webhook_url' => SYNTHETIC_WEBHOOK_URL],
    'expected' => [
        'ok' => true,
        'webhook_url' => $cardWithTo->getWebhookUrl(),
        'to_not_given' => $cardWithTo->toNotGiven(),
    ],
];

$cardCases[] = [
    'id' => 'card:to:not-given-default',
    'ability' => 'card.to',
    'input' => ['webhook_url' => null, 'call_to' => false],
    'expected' => [
        'to_not_given' => MicrosoftTeamsAdaptiveCard::create()->toNotGiven(),
    ],
];

$cardCases[] = [
    'id' => 'card:to:empty-throws',
    'ability' => 'card.to',
    'input' => ['webhook_url' => ''],
    'expected' => captureOutcome(static fn () => MicrosoftTeamsAdaptiveCard::create()->to('')),
];

$cardCases[] = [
    'id' => 'card:to:null-throws',
    'ability' => 'card.to',
    'input' => ['webhook_url' => null, 'call_to' => true],
    'expected' => captureOutcome(static fn () => MicrosoftTeamsAdaptiveCard::create()->to(null)),
];

$cardCases[] = [
    'id' => 'card:content:text-block-empty-defaults',
    'ability' => 'block.text_block',
    'input' => ['block' => 'TextBlock', 'options' => new stdClass],
    'expected' => [
        'block' => TextBlock::create()->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->content([TextBlock::create()])->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:content:text-blocks-defaults',
    'ability' => 'block.text_block',
    'input' => ['texts' => ['First line', 'Second line']],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->content([
                TextBlock::create()->setText('First line'),
                TextBlock::create()->setText('Second line'),
            ])
            ->toArray(),
    ],
];

$fullTextBlock = TextBlock::create()
    ->setText('Deployment **v1.2.3** succeeded — café 🚀')
    ->setColor('Good')
    ->setWrap(false)
    ->setSpacing('ExtraLarge')
    ->setSeparator(true)
    ->setFontType('Monospace')
    ->setSize('ExtraLarge')
    ->setWeight('Bolder')
    ->setIsSubtle(true)
    ->setStyle('Heading')
    ->setHorizontalAlignment('Center')
    ->setMaximumLines(3);

$cardCases[] = [
    'id' => 'card:content:text-block-all-options',
    'ability' => 'block.text_block',
    'input' => [
        'text' => 'Deployment **v1.2.3** succeeded — café 🚀',
        'color' => 'Good',
        'wrap' => false,
        'spacing' => 'ExtraLarge',
        'separator' => true,
        'fontType' => 'Monospace',
        'size' => 'ExtraLarge',
        'weight' => 'Bolder',
        'isSubtle' => true,
        'style' => 'Heading',
        'horizontalAlignment' => 'Center',
        'maxLines' => 3,
    ],
    'expected' => [
        'block' => $fullTextBlock->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->content([$fullTextBlock])->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:content:icon-minimal',
    'ability' => 'block.icon',
    'input' => ['name' => 'Alert'],
    'expected' => [
        'block' => Icon::create()->setName('Alert')->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->content([
                Icon::create()->setName('Alert'),
                Icon::create()->setName('Alert'),
            ])
            ->toArray(),
    ],
];

$fullIcon = Icon::create()
    ->setName('CheckmarkCircle')
    ->setColor('Good')
    ->setSpacing('Medium')
    ->setSeparator(true)
    ->setSize('Large')
    ->setStyle('Filled')
    ->setHorizontalAlignment('Right');

$cardCases[] = [
    'id' => 'card:content:icon-all-options',
    'ability' => 'block.icon',
    'input' => [
        'name' => 'CheckmarkCircle',
        'color' => 'Good',
        'spacing' => 'Medium',
        'separator' => true,
        'size' => 'Large',
        'style' => 'Filled',
        'horizontalAlignment' => 'Right',
    ],
    'expected' => [
        'block' => $fullIcon->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->content([$fullIcon])->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:content:fact-minimal',
    'ability' => 'block.fact',
    'input' => ['title' => 'Environment', 'value' => 'staging'],
    'expected' => [
        'fact' => Fact::create()->setTitle('Environment')->setValue('staging')->toArray(),
        'empty_fact' => Fact::create()->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:content:fact-set-empty',
    'ability' => 'block.fact_set',
    'input' => ['facts' => []],
    'expected' => [
        'block' => FactSet::create()->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->content([FactSet::create()])->toArray(),
    ],
];

$fullFactSet = FactSet::create()
    ->setSpacing('ExtraLarge')
    ->setSeparator(true)
    ->setFacts([
        Fact::create()->setTitle('Release')->setValue('v0.1.0'),
        Fact::create()->setTitle('Region')->setValue('eu-west-1'),
    ]);

$cardCases[] = [
    'id' => 'card:content:fact-set-all-options',
    'ability' => 'block.fact_set',
    'input' => [
        'spacing' => 'ExtraLarge',
        'separator' => true,
        'facts' => [
            ['title' => 'Release', 'value' => 'v0.1.0'],
            ['title' => 'Region', 'value' => 'eu-west-1'],
        ],
    ],
    'expected' => [
        'block' => $fullFactSet->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->content([$fullFactSet])->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:content:append-multiple-calls',
    'ability' => 'card.content',
    'input' => ['batches' => [['Alpha'], ['Beta', 'Gamma']]],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->content([TextBlock::create()->setText('Alpha')])
            ->content([
                TextBlock::create()->setText('Beta'),
                TextBlock::create()->setText('Gamma'),
            ])
            ->toArray(),
    ],
];

$minimalAction = ActionOpenUrl::create()
    ->setTitle('View Build')
    ->setUrl('https://example.test/builds/42');

$cardCases[] = [
    'id' => 'card:actions:open-url-minimal',
    'ability' => 'action.open_url',
    'input' => ['title' => 'View Build', 'url' => 'https://example.test/builds/42'],
    'expected' => [
        'action' => $minimalAction->toArray(),
        'empty_action' => ActionOpenUrl::create()->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->actions([$minimalAction])->toArray(),
    ],
];

$fullAction = ActionOpenUrl::create()
    ->setTitle('Open Dashboard')
    ->setMode('Primary')
    ->setStyle('Positive')
    ->setUrl('https://example.test/dashboard');

$cardCases[] = [
    'id' => 'card:actions:open-url-all-options',
    'ability' => 'action.open_url',
    'input' => [
        'title' => 'Open Dashboard',
        'mode' => 'Primary',
        'style' => 'Positive',
        'url' => 'https://example.test/dashboard',
    ],
    'expected' => [
        'action' => $fullAction->toArray(),
        'payload' => MicrosoftTeamsAdaptiveCard::create()->actions([$fullAction])->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:actions:append-multiple-calls',
    'ability' => 'card.actions',
    'input' => [
        'batches' => [
            [['title' => 'Primary', 'url' => 'https://example.test/a']],
            [['title' => 'Secondary', 'url' => 'https://example.test/b']],
        ],
    ],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->actions([ActionOpenUrl::create()->setTitle('Primary')->setUrl('https://example.test/a')])
            ->actions([ActionOpenUrl::create()->setTitle('Secondary')->setUrl('https://example.test/b')])
            ->toArray(),
    ],
];

$cardCases[] = [
    'id' => 'card:full:combined-card',
    'ability' => 'card.to_array',
    'input' => ['scenario' => 'combined'],
    'expected' => [
        'payload' => MicrosoftTeamsAdaptiveCard::create()
            ->title('Subscription Created')
            ->fullWidth()
            ->content([
                TextBlock::create()
                    ->setText('You received a **new subscription**.')
                    ->setFontType('Monospace')
                    ->setWeight('Bolder')
                    ->setSize('ExtraLarge')
                    ->setSpacing('ExtraLarge')
                    ->setStyle('Heading')
                    ->setHorizontalAlignment('Center')
                    ->setSeparator(true),
                Icon::create()
                    ->setName('Alert')
                    ->setColor('Accent')
                    ->setStyle('Filled'),
                FactSet::create()
                    ->setSpacing('ExtraLarge')
                    ->setSeparator(true)
                    ->setFacts([
                        Fact::create()->setTitle('Plan')->setValue('Starter'),
                        Fact::create()->setTitle('Created')->setValue('Today'),
                    ]),
            ])
            ->actions([
                ActionOpenUrl::create()
                    ->setMode('Primary')
                    ->setStyle('Positive')
                    ->setTitle('View Account')
                    ->setUrl('https://example.test/accounts/100'),
            ])
            ->toArray(),
    ],
];

// =============================================================================
// 2. HTTP client cases (client.json)
// =============================================================================

$clientCases = [];

$basicPayload = MicrosoftTeamsAdaptiveCard::create()
    ->title('Build Passed')
    ->content([TextBlock::create()->setText('All checks succeeded.')])
    ->toArray();

// 200 OK
$mock = makeMockTeams([new Response(200, ['Content-Type' => 'text/plain'], '1')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:send:basic-200',
    'ability' => 'client.send',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 200, 'body' => '1'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// 202 Accepted (Power Automate Workflows)
$mock = makeMockTeams([new Response(202, [], '')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:send:accepted-202',
    'ability' => 'client.send',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 202, 'body' => ''],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Empty webhook URL
$mock = makeMockTeams([]);
$outcome = captureOutcome(static fn () => $mock['teams']->send('', $basicPayload));
$clientCases[] = [
    'id' => 'client:error:missing-webhook-url',
    'ability' => 'client.missing_webhook_url',
    'input' => ['url' => '', 'payload' => $basicPayload],
    'mock_response' => null,
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// HTTP 400
$mock = makeMockTeams([new Response(400, ['Content-Type' => 'text/plain'], 'Bad payload received by generic incoming webhook.')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:http-400-bad-request',
    'ability' => 'client.http_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 400, 'body' => 'Bad payload received by generic incoming webhook.'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// HTTP 401
$mock = makeMockTeams([new Response(401, ['Content-Type' => 'application/json'], '{"error":{"code":"AuthorizationFailed","message":"The authentication credentials are not valid."}}')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:http-401-unauthorized',
    'ability' => 'client.http_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 401, 'body' => '{"error":{"code":"AuthorizationFailed","message":"The authentication credentials are not valid."}}'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// HTTP 404
$mock = makeMockTeams([new Response(404, ['Content-Type' => 'text/plain'], 'Not Found')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:http-404-not-found',
    'ability' => 'client.http_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 404, 'body' => 'Not Found'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// HTTP 429
$mock = makeMockTeams([new Response(429, ['Content-Type' => 'text/plain', 'Retry-After' => '5'], 'Too Many Requests')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:http-429-rate-limited',
    'ability' => 'client.http_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 429, 'body' => 'Too Many Requests', 'retry_after' => '5'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// HTTP 500
$mock = makeMockTeams([new Response(500, ['Content-Type' => 'text/plain'], 'Internal Server Error')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:http-500-server-error',
    'ability' => 'client.http_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['status' => 500, 'body' => 'Internal Server Error'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Transport connect failure
$mock = makeMockTeams([new ConnectException('Connection refused', new Request('POST', SYNTHETIC_WEBHOOK_URL))]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:communication-connect',
    'ability' => 'client.communication_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['transport_error' => 'connect'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Transport unexpected exception
$mock = makeMockTeams([new RuntimeException('Unexpected transport failure')]);
$outcome = captureOutcome(static fn () => $mock['teams']->send(SYNTHETIC_WEBHOOK_URL, $basicPayload));
$clientCases[] = [
    'id' => 'client:error:communication-unexpected',
    'ability' => 'client.communication_error',
    'input' => ['url' => SYNTHETIC_WEBHOOK_URL, 'payload' => $basicPayload],
    'mock_response' => ['transport_error' => 'unexpected'],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// =============================================================================
// 3. Notification channel cases (channel.json)
// =============================================================================

class SyntheticNotifiable
{
    use Notifiable;

    public function __construct(private readonly ?string $webhookUrl) {}

    public function routeNotificationForMicrosoftTeams(?Notification $notification = null): ?string
    {
        return $this->webhookUrl;
    }
}

class SyntheticCardNotification extends Notification
{
    public function __construct(private readonly mixed $card) {}

    public function toMicrosoftTeams(mixed $notifiable): mixed
    {
        return $this->card;
    }
}

$channelCases = [];

// Route from notifiable
$mock = makeMockTeams([new Response(200, [], '1')]);
$channel = new MicrosoftTeamsChannel($mock['teams']);
$card = MicrosoftTeamsAdaptiveCard::create()
    ->title('Title')
    ->content([TextBlock::create()->setText('Text')]);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticNotifiable(SYNTHETIC_WEBHOOK_URL),
    new SyntheticCardNotification($card)
));
$channelCases[] = [
    'id' => 'channel:send:from-notifiable-route',
    'ability' => 'channel.send_from_notifiable',
    'input' => [
        'notifiable_route' => SYNTHETIC_WEBHOOK_URL,
        'card_to' => null,
        'title' => 'Title',
        'text' => 'Text',
    ],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Route from card ->to()
$mock = makeMockTeams([new Response(200, [], '1')]);
$channel = new MicrosoftTeamsChannel($mock['teams']);
$card = MicrosoftTeamsAdaptiveCard::create()
    ->title('Title')
    ->content([TextBlock::create()->setText('Text')])
    ->to(SYNTHETIC_WEBHOOK_URL);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticNotifiable(null),
    new SyntheticCardNotification($card)
));
$channelCases[] = [
    'id' => 'channel:send:from-card-to',
    'ability' => 'channel.send_from_card_to',
    'input' => [
        'notifiable_route' => null,
        'card_to' => SYNTHETIC_WEBHOOK_URL,
        'title' => 'Title',
        'text' => 'Text',
    ],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Card ->to() precedence over notifiable route
$mock = makeMockTeams([new Response(200, [], '1')]);
$channel = new MicrosoftTeamsChannel($mock['teams']);
$card = MicrosoftTeamsAdaptiveCard::create()
    ->title('Override')
    ->content([TextBlock::create()->setText('Card wins')])
    ->to(SYNTHETIC_ALT_WEBHOOK_URL);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticNotifiable(SYNTHETIC_WEBHOOK_URL),
    new SyntheticCardNotification($card)
));
$channelCases[] = [
    'id' => 'channel:send:card-to-precedence',
    'ability' => 'channel.send_from_card_to',
    'input' => [
        'notifiable_route' => SYNTHETIC_WEBHOOK_URL,
        'card_to' => SYNTHETIC_ALT_WEBHOOK_URL,
        'title' => 'Override',
        'text' => 'Card wins',
    ],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Neither card nor notifiable provides a webhook URL
$mock = makeMockTeams([]);
$channel = new MicrosoftTeamsChannel($mock['teams']);
$card = MicrosoftTeamsAdaptiveCard::create()
    ->title('Missing')
    ->content([TextBlock::create()->setText('No route')]);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticNotifiable(null),
    new SyntheticCardNotification($card)
));
$channelCases[] = [
    'id' => 'channel:error:missing-route-and-card-to',
    'ability' => 'channel.missing_webhook_url',
    'input' => [
        'notifiable_route' => null,
        'card_to' => null,
        'title' => 'Missing',
        'text' => 'No route',
    ],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// Non-card return skips silently without HTTP request
$mock = makeMockTeams([]);
$channel = new MicrosoftTeamsChannel($mock['teams']);
$outcome = captureOutcome(static fn () => $channel->send(
    new SyntheticNotifiable(SYNTHETIC_WEBHOOK_URL),
    new SyntheticCardNotification(null)
));
$channelCases[] = [
    'id' => 'channel:skip:non-card-return',
    'ability' => 'channel.skip_non_card',
    'input' => [
        'notifiable_route' => SYNTHETIC_WEBHOOK_URL,
        'card' => null,
    ],
    'expected' => [
        'outcome' => $outcome,
        'requests' => array_map('normalizeTransaction', $mock['history']),
    ],
];

// =============================================================================
// Write fixture files and manifest
// =============================================================================

$fixturesDir = dirname(__DIR__).'/fixtures';
@mkdir($fixturesDir, 0o755, true);

$files = [
    'card.json' => $cardCases,
    'client.json' => $clientCases,
    'channel.json' => $channelCases,
];

$totalCases = 0;
foreach ($files as $filename => $cases) {
    $totalCases += count($cases);
    file_put_contents(
        $fixturesDir.'/'.$filename,
        json_encode(['cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n"
    );
}

$lock = json_decode((string) file_get_contents(__DIR__.'/composer.lock'), true, 512, JSON_THROW_ON_ERROR);
$packages = [];
foreach ($lock['packages'] as $pkg) {
    if (in_array($pkg['name'], [
        'guzzlehttp/guzzle',
        'illuminate/http',
        'illuminate/notifications',
        'illuminate/support',
        'laravel-notification-channels/microsoft-teams',
    ], true)) {
        $packages[$pkg['name']] = ltrim((string) $pkg['version'], 'v');
    }
}
ksort($packages);

$manifest = [
    'php' => PHP_MAJOR_VERSION.'.'.PHP_MINOR_VERSION,
    'generator' => 'conformance/php/generate.php',
    'packages' => $packages,
    'cases' => $totalCases,
    'files' => array_keys($files),
];
file_put_contents(
    $fixturesDir.'/manifest.json',
    json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n"
);

fwrite(STDOUT, sprintf("Generated %d conformance cases across %d files.\n", $totalCases, count($files)));
