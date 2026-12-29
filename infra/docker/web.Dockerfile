# syntax=docker/dockerfile:1

FROM node:22-alpine AS builder
WORKDIR /usr/src/app

COPY apps/web/package.json apps/web/package-lock.json* ./
RUN if [ -f package-lock.json ]; then npm ci; else npm install; fi

COPY apps/web/ ./

ARG VITE_DEMO_ADMIN_TOKEN=""
ENV VITE_DEMO_ADMIN_TOKEN=${VITE_DEMO_ADMIN_TOKEN}

RUN npm run build

FROM nginx:1.27-alpine AS runtime
COPY infra/docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=builder /usr/src/app/dist /usr/share/nginx/html

EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
