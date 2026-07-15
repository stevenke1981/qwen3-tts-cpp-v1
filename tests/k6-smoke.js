import http from 'k6/http';
import { check, sleep } from 'k6';

export const options = {
  vus: 1,
  iterations: 1,
  thresholds: {
    http_req_failed: ['rate==0'],
  },
};

const baseUrl = __ENV.BASE_URL || 'http://127.0.0.1:8000';
const apiKey = __ENV.API_KEY || 'change-me';

export default function () {
  const response = http.post(
    `${baseUrl}/v1/audio/speech`,
    JSON.stringify({
      model: 'tts-1',
      input: '你好，這是壓力測試。',
      voice: 'default',
      response_format: 'wav',
    }),
    {
      headers: {
        Authorization: `Bearer ${apiKey}`,
        'Content-Type': 'application/json',
      },
      timeout: '30m',
    },
  );
  check(response, {
    'status is 200': (r) => r.status === 200,
    'audio is non-empty': (r) => r.body && r.body.length > 44,
    'content type is audio': (r) => (r.headers['Content-Type'] || '').startsWith('audio/'),
  });
  sleep(1);
}
