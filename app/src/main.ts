import { createApp } from 'vue'
import '../../styles/theme-tokens.css'
import '../../styles/components.css'
import './desktop.css'
import App from './App.vue'
import './panels.css'

createApp(App).directive('focus', { mounted: element => element.focus() }).mount('#app')
