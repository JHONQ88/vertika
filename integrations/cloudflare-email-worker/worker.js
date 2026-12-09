import PostalMime from 'postal-mime';

function arrayBufferToBase64(buffer) {
  const bytes = new Uint8Array(buffer);
  const chunkSize = 0x8000;
  let binary = '';
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

export default {
  async email(message, env, _ctx) {
    const rawBuffer = await new Response(message.raw).arrayBuffer();
    const parsed = await PostalMime.parse(rawBuffer);

    const attachments = (parsed.attachments || [])
      .filter((att) => {
        const name = (att.filename || '').toLowerCase();
        const mime = (att.mimeType || '').toLowerCase();
        return (
          name.endsWith('.xml') ||
          name.endsWith('.zip') ||
          mime.includes('xml') ||
          mime.includes('zip')
        );
      })
      .map((att) => ({
        filename: att.filename || 'adjunto.xml',
        contentType: att.mimeType || 'application/octet-stream',
        contentBase64:
          typeof att.content === 'string'
            ? btoa(unescape(encodeURIComponent(att.content)))
            : arrayBufferToBase64(att.content),
      }));

    if (attachments.length === 0) {
      return;
    }

    const payload = {
      to: message.to,
      from: message.from,
      subject: parsed.subject || message.headers.get('subject') || '',
      messageId: parsed.messageId || message.headers.get('message-id') || '',
      attachments,
    };

    const webhookUrl = env.VERTIKA_WEBHOOK_URL || 'https://vertika-api.onrender.com/api/v1/webhooks/inbound-invoice';
    const res = await fetch(webhookUrl, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Vertika-Inbound-Secret': env.INBOUND_EMAIL_SECRET || '',
      },
      body: JSON.stringify(payload),
    });

    if (!res.ok) {
      const errText = await res.text().catch(() => '');
      throw new Error(`Vértika webhook HTTP ${res.status}: ${errText}`);
    }
  },
};
